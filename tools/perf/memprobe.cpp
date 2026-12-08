// memprobe: where a running OST's memory is, from inside it (TASK-0492).
// A diagnostic LD_PRELOAD library, not part of OST; build it against the
// same Qt the app runs on:
//
//   g++ -O1 -fPIC -shared -std=c++17 tools/perf/memprobe.cpp -o memprobe.so \
//       $(pkg-config --cflags --libs Qt6Quick Qt6Qml Qt6Gui Qt6Core)
//   MEMPROBE_AT=150 MEMPROBE_OUT=/tmp/probe.txt LD_PRELOAD=$PWD/memprobe.so \
//       ost-desktop --perf-test --perf-suite=idle --perf-idle-secs=900
//
// MEMPROBE_AT seconds after the application exists, on the GUI thread, it
// writes to MEMPROBE_OUT:
// - WINDOW: each top-level window's QObject count;
// - TOP: the main window's first-level children by objects in their
//   subtree (QObject children and child items), named "id:Type";
// - TYPE: the most common object types; glibc's malloc_stats on stderr.
// Then, by variable:
// - MEMPROBE_DRILL_MIN=<n>: the subtrees of the large TOP rows, down to
//   those with n objects;
// - MEMPROBE_POPUPS=1: every closed popup (QQuickPopup) by objects, with
//   its owners;
// - MEMPROBE_KILL=all|id,id,...: deletes those TOP subtrees one by one
//   (largest first), after a GC and malloc_trim each time, and logs what
//   each held: the allocator's bytes in use (mallinfo2) and RSS and
//   anonymous memory (smaps_rollup);
// - MEMPROBE_TRIMFILES=1: drops the clean pages of read-only file
//   mappings (as mem_trim::trim_working_set does) and samples RSS every
//   10 s after;
// - MEMPROBE_RELEASE=1: QQuickWindow::releaseResources() on every window;
// - MEMPROBE_TRIMCACHE=1: QQmlEngine::trimComponentCache().
// Deleting live QML may make the app misbehave: only for measuring.
#include <QtCore/QCoreApplication>
#include <QtCore/QFile>
#include <QtCore/QHash>
#include <QtCore/QMetaObject>
#include <QtCore/QSet>
#include <QtCore/QTextStream>
#include <QtCore/QThread>
#include <QtCore/QTimer>
#include <QtGui/QGuiApplication>
#include <QtGui/QWindow>
#include <QtQml/QQmlContext>
#include <QtQml/QQmlEngine>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>
#include <algorithm>
#include <cstdio>
#include <cstdlib>
#include <fstream>
#include <malloc.h>
#include <sstream>
#include <string>
#include <sys/mman.h>
#include <thread>
#include <unistd.h>

namespace {
QFile *out = nullptr;
void say(const QString &s)
{
    if (out) {
        out->write(s.toUtf8() + "\n");
        out->flush();
    }
}

struct Mem
{
    double heap, mapped, rss, anon, pss;
};
Mem mem()
{
    struct mallinfo2 m = mallinfo2();
    Mem r {m.uordblks / 1048576.0, m.hblkhd / 1048576.0, 0, 0, 0};
    FILE *f = fopen("/proc/self/smaps_rollup", "r");
    char line[256];
    while (f && fgets(line, sizeof line, f)) {
        long kb;
        if (sscanf(line, "Rss: %ld", &kb) == 1)
            r.rss = kb / 1024.0;
        else if (sscanf(line, "Pss: %ld", &kb) == 1)
            r.pss = kb / 1024.0;
        else if (sscanf(line, "Anonymous: %ld", &kb) == 1)
            r.anon = kb / 1024.0;
    }
    if (f)
        fclose(f);
    return r;
}
QString fmt(const Mem &m)
{
    return QString("heap=%1 mapped=%2 rss=%3 anon=%4 pss=%5")
            .arg(m.heap, 0, 'f', 1)
            .arg(m.mapped, 0, 'f', 1)
            .arg(m.rss, 0, 'f', 1)
            .arg(m.anon, 0, 'f', 1)
            .arg(m.pss, 0, 'f', 1);
}

QString nameOf(QObject *o)
{
    QString id;
    if (QQmlContext *c = qmlContext(o))
        id = c->nameForObject(o);
    QString cls = o->metaObject()->className();
    if (id.isEmpty())
        id = o->objectName();
    return (id.isEmpty() ? QString("?") : id) + ":" + cls;
}

void walk(QObject *o, QSet<QObject *> &seen, int &n, QHash<QString, int> *types)
{
    if (!o || seen.contains(o))
        return;
    seen.insert(o);
    n++;
    if (types)
        (*types)[o->metaObject()->className()]++;
    for (QObject *c : o->children())
        walk(c, seen, n, types);
    if (auto *it = qobject_cast<QQuickItem *>(o))
        for (QQuickItem *c : it->childItems())
            walk(c, seen, n, types);
}

int countOf(QObject *o)
{
    QSet<QObject *> seen;
    int n = 0;
    walk(o, seen, n, nullptr);
    return n;
}
// Children of o (QObject and child items), deduplicated.
QList<QObject *> kids(QObject *o)
{
    QList<QObject *> r;
    QSet<QObject *> s;
    for (QObject *c : o->children())
        if (!s.contains(c)) {
            s.insert(c);
            r << c;
        }
    if (auto *it = qobject_cast<QQuickItem *>(o))
        for (QQuickItem *c : it->childItems())
            if (!s.contains(c)) {
                s.insert(c);
                r << c;
            }
    if (auto *w = qobject_cast<QQuickWindow *>(o)) {
        QObject *ci = w->contentItem();
        if (!s.contains(ci))
            r << ci;
    }
    return r;
}
void drill(QObject *o, int depth, int min, int maxDepth)
{
    QList<QPair<int, QObject *>> l;
    for (QObject *c : kids(o)) {
        int n = countOf(c);
        if (n >= min)
            l << qMakePair(n, c);
    }
    std::sort(l.begin(), l.end(), [](auto &a, auto &b) { return a.first > b.first; });
    for (auto &x : l) {
        say(QString("%1%2 %3").arg(QString(depth * 2, ' ')).arg(x.first).arg(nameOf(x.second)));
        if (depth < maxDepth)
            drill(x.second, depth + 1, min, maxDepth);
    }
}

void settle(QQmlEngine *e)
{
    for (int i = 0; i < 3; i++) {
        QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
        QCoreApplication::processEvents();
        if (e)
            e->collectGarbage();
    }
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
    malloc_trim(0);
}

// Unmap clean read-only file pages (no anonymous/COW pages in the mapping).
double trimFiles()
{
    std::ifstream f("/proc/self/smaps");
    std::string line, perms, path;
    unsigned long lo = 0, hi = 0;
    long anon = 0, rss = 0, swp = 0;
    double freed = 0;
    auto flush = [&]() {
        if (hi > lo && (perms == "r-xp" || perms == "r--p") && !path.empty() && path[0] == '/' && anon == 0 && swp == 0
            && rss > 0) {
            if (madvise((void *)lo, hi - lo, MADV_DONTNEED) == 0)
                freed += rss / 1024.0;
        }
    };
    while (std::getline(f, line)) {
        if (!line.empty() && isxdigit(line[0]) && line.find('-') < 17 && line.find(':') > 20) {
            flush();
            std::istringstream is(line);
            std::string range, off, dev, inode;
            is >> range >> perms >> off >> dev >> inode;
            std::getline(is, path);
            path.erase(0, path.find_first_not_of(' '));
            lo = std::stoul(range.substr(0, range.find('-')), nullptr, 16);
            hi = std::stoul(range.substr(range.find('-') + 1), nullptr, 16);
            anon = rss = swp = 0;
        } else if (line.rfind("Anonymous:", 0) == 0)
            anon = std::stol(line.substr(10));
        else if (line.rfind("Rss:", 0) == 0)
            rss = std::stol(line.substr(4));
        else if (line.rfind("Swap:", 0) == 0)
            swp = std::stol(line.substr(5));
    }
    flush();
    return freed;
}
QString priv()
{
    FILE *f = fopen("/proc/self/smaps_rollup", "r");
    char line[256];
    long pc = 0, pd = 0, kb;
    while (f && fgets(line, sizeof line, f)) {
        if (sscanf(line, "Private_Clean: %ld", &kb) == 1)
            pc = kb;
        else if (sscanf(line, "Private_Dirty: %ld", &kb) == 1)
            pd = kb;
    }
    if (f)
        fclose(f);
    return QString("private=%1").arg((pc + pd) / 1024.0, 0, 'f', 1);
}

void probe()
{
    QString path = qEnvironmentVariable("MEMPROBE_OUT", "/tmp/memprobe.txt");
    out = new QFile(path);
    out->open(QIODevice::WriteOnly | QIODevice::Truncate);
    QQmlEngine *engine = nullptr;
    QList<QPair<int, QObject *>> tops;
    QSet<QObject *> seen;
    QHash<QString, int> types;
    int total = 0;
    for (QWindow *w : QGuiApplication::topLevelWindows()) {
        if (!engine)
            engine = qmlEngine(w);
        int nw = 0;
        QSet<QObject *> wseen;
        walk(w, wseen, nw, nullptr);
        say(QString("WINDOW %1 visible=%2 objects=%3").arg(nameOf(w)).arg(w->isVisible()).arg(nw));
    }
    // Per first-level child of each window (QObject children and content items).
    for (QWindow *w : QGuiApplication::topLevelWindows()) {
        if (w->parent())
            continue;
        QList<QObject *> firsts = w->children();
        if (auto *qw = qobject_cast<QQuickWindow *>(w))
            for (QQuickItem *c : qw->contentItem()->childItems())
                firsts << c;
        seen.insert(w);
        if (auto *qw = qobject_cast<QQuickWindow *>(w))
            seen.insert(qw->contentItem());
        for (QObject *c : firsts) {
            if (seen.contains(c))
                continue;
            int n = 0;
            walk(c, seen, n, &types);
            total += n;
            tops << qMakePair(n, c);
        }
    }
    std::sort(tops.begin(), tops.end(), [](auto &a, auto &b) { return a.first > b.first; });
    say(QString("TOTAL objects=%1 firsts=%2").arg(total).arg(tops.size()));
    for (auto &t : tops)
        if (t.first >= 20)
            say(QString("TOP %1 %2").arg(t.first, 6).arg(nameOf(t.second)));
    QList<QPair<int, QString>> tl;
    for (auto it = types.begin(); it != types.end(); ++it)
        tl << qMakePair(it.value(), it.key());
    std::sort(tl.begin(), tl.end(), [](auto &a, auto &b) { return a.first > b.first; });
    for (int i = 0; i < std::min<int>(60, tl.size()); i++)
        say(QString("TYPE %1 %2").arg(tl[i].first, 6).arg(tl[i].second));
    int dmin = qEnvironmentVariableIntValue("MEMPROBE_DRILL_MIN");
    if (dmin > 0) {
        for (auto &t : tops)
            if (t.first >= 1000) {
                say(QString("DRILL %1 %2").arg(t.first).arg(nameOf(t.second)));
                drill(t.second, 1, dmin, 9);
            }
        for (QWindow *w : QGuiApplication::topLevelWindows())
            if (!w->isVisible()) {
                int n = countOf(w);
                if (n >= 1000) {
                    say(QString("DRILLW %1 %2").arg(n).arg(nameOf(w)));
                    drill(w, 1, dmin, 9);
                }
            }
    }
    if (qEnvironmentVariableIntValue("MEMPROBE_POPUPS") > 0) {
        // Every closed popup (QQuickPopup) by its subtree's objects, with its owner chain.
        QList<QPair<int, QObject *>> pops;
        QSet<QObject *> all;
        int dummy = 0;
        for (QWindow *w : QGuiApplication::topLevelWindows())
            walk(w, all, dummy, nullptr);
        for (QObject *o : all)
            if (o->inherits("QQuickPopup") && !o->property("visible").toBool())
                pops << qMakePair(countOf(o), o);
        std::sort(pops.begin(), pops.end(), [](auto &a, auto &b) { return a.first > b.first; });
        // The total counts each object once: closed popups inside other
        // closed popups share their objects (each row below counts its own
        // subtree, nested popups included).
        QSet<QObject *> inPopups;
        int tot = 0;
        for (auto &x : pops)
            walk(x.second, inPopups, tot, nullptr);
        say(QString("POPUPS closed=%1 objects=%2 (each counted once)").arg(pops.size()).arg(tot));
        for (int i = 0; i < std::min<int>(80, pops.size()); i++) {
            QString chain;
            QObject *p = pops[i].second->parent();
            for (int d = 0; p && d < 4; d++, p = p->parent())
                chain += " < " + nameOf(p);
            say(QString("POP %1 %2%3").arg(pops[i].first, 5).arg(nameOf(pops[i].second)).arg(chain));
        }
    }
    fflush(stderr);
    say("MALLOC_STATS (stderr)");
    malloc_stats();
    if (qEnvironmentVariableIntValue("MEMPROBE_RELEASE") > 0) {
        settle(engine);
        Mem a = mem();
        say("RELEASE before " + fmt(a) + " " + priv());
        for (QWindow *w : QGuiApplication::topLevelWindows())
            if (auto *qw = qobject_cast<QQuickWindow *>(w))
                qw->releaseResources();
        QTimer::singleShot(3000, qApp, [engine, a] {
            settle(engine);
            Mem b = mem();
            say(QString("RELEASE dheap=%1 dmapped=%2 drss=%3 danon=%4 :: ")
                        .arg(a.heap - b.heap, 0, 'f', 1)
                        .arg(a.mapped - b.mapped, 0, 'f', 1)
                        .arg(a.rss - b.rss, 0, 'f', 1)
                        .arg(a.anon - b.anon, 0, 'f', 1)
                + fmt(b) + " " + priv());
            QTimer::singleShot(20000, qApp, [] { say("RELEASE +20s " + fmt(mem()) + " " + priv()); });
        });
        return;
    }
    if (qEnvironmentVariableIntValue("MEMPROBE_TRIMCACHE") > 0 && engine) {
        settle(engine);
        Mem a = mem();
        engine->trimComponentCache();
        settle(engine);
        Mem b = mem();
        say(QString("TRIMCACHE dheap=%1 drss=%2 :: %3")
                    .arg(a.heap - b.heap, 0, 'f', 1)
                    .arg(a.rss - b.rss, 0, 'f', 1)
                    .arg(fmt(b)));
        return;
    }
    if (qEnvironmentVariableIntValue("MEMPROBE_TRIMFILES") > 0) {
        say("TRIM before " + fmt(mem()) + " " + priv());
        double fr = trimFiles();
        say(QString("TRIM freed_rss_mb=%1 after ").arg(fr, 0, 'f', 1) + fmt(mem()) + " " + priv());
        for (int i = 1; i <= 6; i++) {
            QTimer::singleShot(i * 10000, qApp,
                               [i] { say(QString("TRIM +%1s ").arg(i * 10) + fmt(mem()) + " " + priv()); });
        }
        return;
    }
    QString kill = qEnvironmentVariable("MEMPROBE_KILL");
    if (kill.isEmpty()) {
        say("DONE");
        return;
    }
    QStringList names = kill.split(',');
    settle(engine);
    Mem before = mem();
    say("BASE " + fmt(before));
    for (auto &t : tops) {
        if (t.first < 40)
            continue;
        QString nm = nameOf(t.second);
        if (kill != "all" && !names.contains(nm.section(':', 0, 0)))
            continue;
        QPointer<QObject> p(t.second);
        if (!p)
            continue;
        if (auto *it = qobject_cast<QQuickItem *>(p.data()))
            it->setVisible(false);
        delete p.data();
        settle(engine);
        Mem now = mem();
        say(QString("KILL %1 objs=%2 dheap=%3 dmapped=%4 drss=%5 danon=%6 :: %7")
                    .arg(nm)
                    .arg(t.first)
                    .arg(before.heap - now.heap, 0, 'f', 1)
                    .arg(before.mapped - now.mapped, 0, 'f', 1)
                    .arg(before.rss - now.rss, 0, 'f', 1)
                    .arg(before.anon - now.anon, 0, 'f', 1)
                    .arg(fmt(now)));
        before = now;
    }
    say("DONE");
}

__attribute__((constructor)) void start()
{
    const char *at = getenv("MEMPROBE_AT");
    if (!at)
        return;
    int secs = atoi(at);
    std::thread([secs] {
        while (!QCoreApplication::instance())
            usleep(100000);
        sleep(secs);
        QMetaObject::invokeMethod(QCoreApplication::instance(), [] { probe(); }, Qt::QueuedConnection);
    }).detach();
}
} // namespace
