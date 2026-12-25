// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Qt WebEngine needs Qt Quick on a graphics API it can share textures with,
// chosen before the QGuiApplication exists. OST doesn't link Qt WebEngine:
// QML loads it (its QtWebEngine import) the first time a web page is shown
// (TASK-0492), so this one call is plain Qt Quick.
#include <QtCore/QCoreApplication>
#include <QtCore/QPointer>
#include <QtCore/QTimer>
#include <QtGui/QKeyEvent>
#include <QtGui/QMouseEvent>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>

extern "C" void ost_webengine_initialize() noexcept
{
    // What QtWebEngineQuick::initialize() does (Qt 6.10; its
    // QtWebEngineCore::initialize() is empty): OpenGL, unless an API Qt
    // WebEngine also supports was chosen.
    const auto api = QQuickWindow::graphicsApi();
    if (api != QSGRendererInterface::OpenGL && api != QSGRendererInterface::Vulkan && api != QSGRendererInterface::Metal
        && api != QSGRendererInterface::Direct3D11)
        QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);
}

#include <QtCore/QLibraryInfo>
#include <QtCore/QMetaEnum>
#include <QtCore/QMetaProperty>
#include <atomic>
#include <dlfcn.h>

// Qt WebEngine's libraries opened ahead of the silent renewal, on whatever
// thread calls this (the backend calls it off the UI thread): opening them
// reads their pages and applies their relocations, 30-50 ms that the UI
// thread would otherwise spend when the renewal's page imports QtWebEngine
// (TASK-0492). Opening its QML plugin opens Qt WebEngine with it; the QML
// import then finds them loaded. They stay open, as after any web page.
// True once they are (false where the plugin isn't at Qt's QML path, as in
// a bundle that moved it: the import then loads them as before).
extern "C" bool ost_webengine_preload() noexcept
{
    static std::atomic<bool> loaded {false};
    if (loaded.load())
        return true;
    const QByteArray plugin =
#if defined(__APPLE__)
            (QLibraryInfo::path(QLibraryInfo::QmlImportsPath)
             + QStringLiteral("/QtWebEngine/libqtwebenginequickplugin.dylib"))
#else
            (QLibraryInfo::path(QLibraryInfo::QmlImportsPath)
             + QStringLiteral("/QtWebEngine/libqtwebenginequickplugin.so"))
#endif
                    .toLocal8Bit();
    // (RTLD_NOW: their symbols bound here too, not one by one on the UI
    // thread as the first view calls them.)
    if (dlopen(plugin.constData(), RTLD_NOW | RTLD_LOCAL))
        loaded.store(true);
    return loaded.load();
}

#include <QtCore/QList>
#include <QtCore/QSet>
#include <QtGui/QGuiApplication>
#include <QtQml/QQmlApplicationEngine>

// Quitting in order (TASK-0510). A WebEngineView's runJavaScript (and
// printToPdf) reply calls qmlEngine(view)->toScriptValue(result), and Qt
// WebEngine delivers the replies still queued in Chromium whenever a web
// profile goes (~ProfileAdapter flushes Chromium's UI messages) and when
// the application goes. Destroying the QML engine deleted the main
// window, which first ends the QML context of everything in it and then
// deletes its children: the shared web profile (Main.qml's
// WebEngineProfilePrototype) went before the views, its flush delivered a
// reply to a view whose context had ended, and qmlEngine() was null: a
// segfault at 0x10 in QJSEngine::create (libQt6Qml), on 1 in 3 to 1 in 20
// quits. OST's views poll their pages with runJavaScript (the video
// filter host every 250 ms, Loop, Copilot, web apps), so a reply is often
// on its way as OST quits. So the quit goes in order:
//  1. (the QML engine still alive) the deleteLater()s pending when the
//     event loop ended are done, and the web profiles are deleted, which
//     closes every page on them (Qt WebEngine releases a profile's views
//     first, as it does when the engine deletes the profile) and delivers
//     Chromium's pending replies while QML can still take them;
//  2. the QML engine goes (no profile is left to flush in between);
//  3. views that outlived it are deleted, so none is left when the
//     application goes and Qt WebEngine flushes for the last time.
namespace {
QList<QPointer<QObject>> quitViews;

void noteWeb(QObject *o, QSet<QObject *> &seen, QList<QPointer<QObject>> &profiles)
{
    if (!o || seen.contains(o))
        return;
    seen.insert(o);
    if (o->inherits("QQuickWebEngineView"))
        quitViews.append(o);
    // A WebEngineProfilePrototype owns the profile it makes (deleting the
    // profile itself would leave it a dangling pointer).
    else if (o->inherits("QQuickWebEngineProfilePrototype"))
        profiles.append(o);
    for (QObject *c : o->children())
        noteWeb(c, seen, profiles);
    // Items shown in another item (a Loader's, a window's) are its child
    // items, not always its QObject children.
    if (auto *item = qobject_cast<QQuickItem *>(o))
        for (QQuickItem *c : item->childItems())
            noteWeb(c, seen, profiles);
}
} // namespace

// Step 1, after the event loop has ended and before the QML engine is
// destroyed. `views` gets how many web views there are, `profiles` how
// many web profiles were closed.
extern "C" void ost_quit_web_begin(void *engine, int *views, int *profiles) noexcept
{
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
    quitViews.clear();
    QList<QPointer<QObject>> prototypes;
    QSet<QObject *> seen;
    auto *e = static_cast<QQmlApplicationEngine *>(engine);
    noteWeb(e, seen, prototypes);
    for (QObject *o : e->rootObjects())
        noteWeb(o, seen, prototypes);
    // Windows made from script (pop-outs, app windows) have no parent.
    for (QWindow *w : QGuiApplication::allWindows()) {
        noteWeb(w, seen, prototypes);
        if (auto *qw = qobject_cast<QQuickWindow *>(w))
            noteWeb(qw->contentItem(), seen, prototypes);
    }
    int closed = 0;
    for (const QPointer<QObject> &p : std::as_const(prototypes))
        if (p) {
            ++closed;
            delete p.data();
        }
    // What closing the profiles handed to deleteLater() (pages, adapters).
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
    if (views)
        *views = int(quitViews.size());
    if (profiles)
        *profiles = closed;
}

// Step 3, after the QML engine is destroyed and before the application
// is. Returns how many views had outlived the engine.
extern "C" int ost_quit_web_finish() noexcept
{
    int left = 0;
    for (const QPointer<QObject> &v : std::as_const(quitViews))
        if (v) {
            ++left;
            delete v.data();
        }
    quitViews.clear();
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
    return left;
}

// Type text into the window of `item` (a KeyTyper) as real key presses:
// what has focus there (a web view) gets them as typing.
extern "C" void ost_type_keys(void *item, const char *utf8) noexcept
{
    auto *it = static_cast<QQuickItem *>(item);
    // A key (Escape, Return) can close the window, and delete it, while
    // the rest are still to be sent: the guard notices.
    QPointer<QQuickWindow> window = it ? it->window() : nullptr;
    if (!window || !utf8)
        return;
    for (const QChar c : QString::fromUtf8(utf8)) {
        if (!window)
            return;
        int key = c.toUpper().unicode();
        QString text(c);
        Qt::KeyboardModifiers mods = Qt::NoModifier;
        if (c == u'\u0001') {
            // Ctrl+End: to the end of the document.
            key = Qt::Key_End;
            mods = Qt::ControlModifier;
            text.clear();
        } else if (c == u'\u0002') {
            // Shift+Home: select to the start of the line.
            key = Qt::Key_Home;
            mods = Qt::ShiftModifier;
            text.clear();
        } else if (c == u'\u0003') {
            // Shift+F10: the context menu.
            key = Qt::Key_F10;
            mods = Qt::ShiftModifier;
            text.clear();
        } else if (c == u'\u0016') {
            // Ctrl+V: paste.
            key = Qt::Key_V;
            mods = Qt::ControlModifier;
            text.clear();
        } else if (c == u'\u001a') {
            // Ctrl+Z: undo.
            key = Qt::Key_Z;
            mods = Qt::ControlModifier;
            text.clear();
        } else if (c == u'\u001b') {
            key = Qt::Key_Escape;
            text = QStringLiteral("\x1b");
        } else if (c == u'\b') {
            key = Qt::Key_Backspace;
            text = QStringLiteral("\b");
        } else if (c.unicode() >= 0xE001 && c.unicode() <= 0xE007) {
            // The harness's cursor keys: Left, Right, Up, Down, Home, End,
            // Tab.
            static const int keys[]
                    = {Qt::Key_Left, Qt::Key_Right, Qt::Key_Up, Qt::Key_Down, Qt::Key_Home, Qt::Key_End, Qt::Key_Tab};
            key = keys[c.unicode() - 0xE001];
            text = c.unicode() == 0xE007 ? QStringLiteral("\t") : QString();
        } else if (c.unicode() >= 0xE100 && c.unicode() < 0xE500) {
            // The harness's chords: U+E1xx Ctrl, U+E2xx Ctrl+Alt, U+E3xx
            // Ctrl+Shift, U+E4xx Alt+Shift, each with the ASCII key xx.
            static const Qt::KeyboardModifiers chord[]
                    = {Qt::ControlModifier, Qt::ControlModifier | Qt::AltModifier,
                       Qt::ControlModifier | Qt::ShiftModifier, Qt::AltModifier | Qt::ShiftModifier};
            mods = chord[(c.unicode() >> 8) - 0xE1];
            key = QChar(c.unicode() & 0xFF).toUpper().unicode();
            text.clear();
        } else if (c == u'\n') {
            key = Qt::Key_Return;
            text = QStringLiteral("\r");
        } else if (c == u'/') {
            key = Qt::Key_Slash;
        } else if (c == u' ') {
            key = Qt::Key_Space;
        }
        QKeyEvent press(QEvent::KeyPress, key, mods, text);
        QCoreApplication::sendEvent(window, &press);
        if (!window)
            return;
        QKeyEvent release(QEvent::KeyRelease, key, mods, text);
        QCoreApplication::sendEvent(window, &release);
    }
}

// Drag the mouse with the left button held across `item`'s window, from
// (x1, y1) to (x2, y2) in the item's coordinates, as a mouse would (a
// press, moves, a release): a text selection in a web view. Only this
// window gets the events.
extern "C" void ost_mouse_drag(void *item, double x1, double y1, double x2, double y2) noexcept
{
    auto *it = static_cast<QQuickItem *>(item);
    QQuickWindow *window = it ? it->window() : nullptr;
    if (!window)
        return;
    // Spread over time as a hand does (press, eight moves, release, 30 ms
    // apart): sent all at once, the page can see the press and release in
    // one frame and miss the drag.
    QPointer<QQuickItem> guard(it);
    auto send = [guard](QEvent::Type type, QPointF local, Qt::MouseButton button, Qt::MouseButtons buttons) {
        QQuickWindow *w = guard ? guard->window() : nullptr;
        if (!w)
            return;
        const QPointF scene = guard->mapToScene(local);
        QMouseEvent e(type, scene, scene, w->mapToGlobal(scene), button, buttons, Qt::NoModifier);
        QCoreApplication::sendEvent(w, &e);
    };
    send(QEvent::MouseMove, QPointF(x1, y1), Qt::NoButton, Qt::NoButton);
    QTimer::singleShot(30, window,
                       [=] { send(QEvent::MouseButtonPress, QPointF(x1, y1), Qt::LeftButton, Qt::LeftButton); });
    for (int i = 1; i <= 8; ++i)
        QTimer::singleShot(30 + 30 * i, window, [=] {
            send(QEvent::MouseMove, QPointF(x1 + (x2 - x1) * i / 8, y1 + (y2 - y1) * i / 8), Qt::NoButton,
                 Qt::LeftButton);
        });
    QTimer::singleShot(30 + 30 * 9 + 60, window,
                       [=] { send(QEvent::MouseButtonRelease, QPointF(x2, y2), Qt::LeftButton, Qt::NoButton); });
}

// Move the mouse to (x, y) in `item`'s coordinates (`press`: 0 none, 1
// press the left button there, 2 release it): the window's items see a
// hover, or a click from a press and a release. Only this window gets them.
extern "C" void ost_mouse_move(void *item, double x, double y, int press) noexcept
{
    auto *it = static_cast<QQuickItem *>(item);
    QQuickWindow *window = it ? it->window() : nullptr;
    if (!window)
        return;
    static quint64 stamp = 1;
    stamp += 20;
    const QPointF scene = it->mapToScene(QPointF(x, y));
    const QEvent::Type type = press == 1 ? QEvent::MouseButtonPress
            : press == 2                 ? QEvent::MouseButtonRelease
                                         : QEvent::MouseMove;
    const Qt::MouseButton button = press ? Qt::LeftButton : Qt::NoButton;
    const Qt::MouseButtons buttons = press == 1 ? Qt::LeftButton : Qt::NoButton;
    QMouseEvent e(type, scene, scene, window->mapToGlobal(scene), button, buttons, Qt::NoModifier);
    e.setTimestamp(stamp);
    QCoreApplication::sendEvent(window, &e);
}

// Single sign-on through Microsoft's identity broker (TASK-0773;
// src/web_sso.rs). The request interceptor that adds the broker's header
// needs Qt WebEngine's C++ API, so it is a plugin of its own,
// libost-websso.so (src/websso_plugin.cpp), in the package's private
// library folder. It is loaded here, by the path web_sso.rs gives, only
// once the broker has answered with a cookie: without the broker nothing
// below runs past ost_websso_hold's list. All on the UI thread.
namespace {
using WebSsoAttach = bool (*)(QObject *);
using WebSsoSet = void (*)(const char *, const char *, int);
using WebSsoTakeUsed = int (*)();
WebSsoAttach webSsoAttach = nullptr;
WebSsoSet webSsoSet = nullptr;
// (Read from the refresher's thread: set once, as the plugin loads.)
std::atomic<WebSsoTakeUsed> webSsoTakeUsed {nullptr};
// The web profiles that want the header: attached once the plugin is in.
QList<QPointer<QObject>> webSsoProfiles;

bool loadWebSsoPlugin(const char *path)
{
    void *handle = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (!handle)
        return false;
    // dlsym returns object pointers; the plugin's functions are extern "C"
    // with exactly these signatures.
    auto *attach = reinterpret_cast<WebSsoAttach>(dlsym(handle, "ost_websso_plugin_attach"));
    auto *set = reinterpret_cast<WebSsoSet>(dlsym(handle, "ost_websso_plugin_set"));
    if (!attach || !set) {
        dlclose(handle);
        return false;
    }
    webSsoAttach = attach;
    webSsoSet = set;
    webSsoTakeUsed.store(reinterpret_cast<WebSsoTakeUsed>(dlsym(handle, "ost_websso_plugin_take_used")));
    return true;
}

// Session cookies (the broker's credential is one) out of crash recovery:
// only persistent ones on disk, where Qt has that policy (6.11; Codex).
// Set as the profile is held, when it is made and before any page of it
// loads: changing the policy later resets the profile's network context,
// which would break a sign-in page already loading (Codex). Read by name,
// as OST doesn't link Qt WebEngine; an older Qt has no such key, and the
// cookie's short stay is the guard there.
void onlyPersistentCookies(QObject *profile)
{
    const QMetaObject *mo = profile->metaObject();
    const int at = mo->indexOfProperty("persistentCookiesPolicy");
    if (at < 0)
        return;
    const QMetaProperty policy = mo->property(at);
    const QMetaEnum values = policy.enumerator();
    bool has = false;
    const int only = values.keyToValue("OnlyPersistentCookies", &has);
    bool allows = false;
    const int allow = values.keyToValue("AllowPersistentCookies", &allows);
    if (!has || !allows || policy.read(profile).toInt() != allow)
        return;
    policy.write(profile, only);
}
} // namespace

// `profile` (a web profile, QQuickWebEngineProfile) wants the header: kept
// (weakly) until the plugin is in, then attached at once by
// ost_websso_enable; attached now if it already is.
extern "C" void ost_websso_hold(void *profile) noexcept
{
    auto *p = static_cast<QObject *>(profile);
    if (!p)
        return;
    for (const QPointer<QObject> &held : std::as_const(webSsoProfiles))
        if (held == p)
            return;
    webSsoProfiles.append(QPointer<QObject>(p));
    onlyPersistentCookies(p);
    if (webSsoAttach)
        webSsoAttach(p);
}

// The broker's cookie, `name=value`, good for `lifetimeMs`: the plugin
// loaded from `path` on the first call, the held profiles given it, and
// the cookie set. False if the plugin couldn't be loaded (nothing changes
// then).
extern "C" bool ost_websso_enable(const char *path, const char *name, const char *value, int lifetimeMs) noexcept
{
    if (!webSsoAttach && (!path || !loadWebSsoPlugin(path)))
        return false;
    webSsoSet(name, value, lifetimeMs);
    webSsoProfiles.removeAll(QPointer<QObject>());
    for (const QPointer<QObject> &p : std::as_const(webSsoProfiles))
        webSsoAttach(p.data());
    return true;
}

// How many sign-in requests used the cookie since the last call (0
// without the plugin). Any thread.
extern "C" int ost_websso_take_used() noexcept
{
    const WebSsoTakeUsed take = webSsoTakeUsed.load();
    return take ? take() : 0;
}

// No header from now on (the broker stopped answering, or OST's account
// isn't the device's); the interceptors stay and add nothing.
extern "C" void ost_websso_disable() noexcept
{
    if (webSsoSet)
        webSsoSet(nullptr, nullptr, 0);
}

#include <QtCore/QDir>
#include <QtCore/QFile>
#include <QtCore/QSaveFile>
#include <QtCore/QStandardPaths>

// Web pages ask for "Segoe UI" (Loop, OneDrive and Microsoft's other pages
// name it first), and a Linux machine rarely has it, so Chromium fell back
// to the system's sans font, about 1.2x as wide as Teams' text (TASK-0975,
// found in TASK-0936). OST ships OST Sans with Segoe UI's widths
// (TASK-0727). Qt registers the FontLoader's copies under a resource path
// Chromium can't open, and nothing maps "Segoe UI" to it.
//
// So, where Segoe UI isn't installed, OST Sans's files go to OST's cache
// folder and into fontconfig's *current* configuration in this process,
// with an alias that prefers OST Sans for "Segoe UI". Chromium uses that
// same configuration (ui/gfx/linux/fontconfig_util.cc: FcConfigGetCurrent,
// never one of its own), and Qt WebEngine's browser side, which answers
// its renderers' font requests, runs in this process. Skia accepts a
// fontconfig substitute when it is the configuration's first family for
// the request, which the alias's <prefer> makes it. Nothing is written to
// the user's fontconfig files, nothing goes into the environment of the
// programs OST starts, and the configuration is only added to, never
// replaced (Chromium checks it is still the current one).
//
// Fontconfig is the one Qt loaded (looked up in the process, so OST doesn't
// link it): none, as where Qt draws without it, and this does nothing.
// Returns how many faces were added, 0 where Segoe UI is installed, -1
// without fontconfig, -2 when the cache folder can't be written, -3 when
// fontconfig refused the faces or the alias.
#if !defined(__APPLE__) && !defined(_WIN32)
extern "C" int ost_webengine_fonts() noexcept
{
    using Config = void;
    using Pattern = void;
    using ObjectSet = void;
    struct FontSet
    {
        int nfont;
        int sfont;
        Pattern **fonts;
    };
    const auto sym = [](const char *name) { return dlsym(RTLD_DEFAULT, name); };
    const auto getCurrent = reinterpret_cast<Config *(*)()>(sym("FcConfigGetCurrent"));
    const auto nameParse = reinterpret_cast<Pattern *(*)(const unsigned char *)>(sym("FcNameParse"));
    const auto objectSetBuild = reinterpret_cast<ObjectSet *(*)(const char *, ...)>(sym("FcObjectSetBuild"));
    const auto fontList = reinterpret_cast<FontSet *(*)(Config *, Pattern *, ObjectSet *)>(sym("FcFontList"));
    const auto fontSetDestroy = reinterpret_cast<void (*)(FontSet *)>(sym("FcFontSetDestroy"));
    const auto patternDestroy = reinterpret_cast<void (*)(Pattern *)>(sym("FcPatternDestroy"));
    const auto objectSetDestroy = reinterpret_cast<void (*)(ObjectSet *)>(sym("FcObjectSetDestroy"));
    const auto addFile = reinterpret_cast<int (*)(Config *, const unsigned char *)>(sym("FcConfigAppFontAddFile"));
    const auto parseMemory
            = reinterpret_cast<int (*)(Config *, const unsigned char *, int)>(sym("FcConfigParseAndLoadFromMemory"));
    if (!getCurrent || !nameParse || !objectSetBuild || !fontList || !fontSetDestroy || !patternDestroy
        || !objectSetDestroy || !addFile || !parseMemory)
        return -1;
    Config *config = getCurrent();
    if (!config)
        return -1;
    // Segoe UI installed (as Theme.font checks): pages get it as they are.
    {
        Pattern *p = nameParse(reinterpret_cast<const unsigned char *>("Segoe UI"));
        ObjectSet *os = objectSetBuild("family", static_cast<const char *>(nullptr));
        FontSet *found = p && os ? fontList(config, p, os) : nullptr;
        const bool installed = found && found->nfont > 0;
        if (found)
            fontSetDestroy(found);
        if (os)
            objectSetDestroy(os);
        if (p)
            patternDestroy(p);
        if (installed)
            return 0;
    }
    const QString base = QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation);
    if (base.isEmpty())
        return -2;
    const QString dir = base + QStringLiteral("/ost/fonts");
    if (!QDir().mkpath(dir))
        return -2;
    int added = 0;
    bool written = true;
    for (const char *face : {"Regular", "Semibold", "Bold", "Semilight", "Light"}) {
        const QString name = QStringLiteral("OSTSans-%1.ttf").arg(QLatin1StringView(face));
        QFile res(QStringLiteral(":/qt/qml/com/ost/desktop/assets/fonts/") + name);
        if (!res.open(QIODevice::ReadOnly))
            continue;
        const QByteArray bytes = res.readAll();
        const QString path = dir + QLatin1Char('/') + name;
        // Written once (whole, by rename: another OST may be starting
        // too), again only when this build's file differs.
        QFile have(path);
        if (!(have.open(QIODevice::ReadOnly) && have.size() == bytes.size() && have.readAll() == bytes)) {
            have.close();
            QSaveFile out(path);
            if (!out.open(QIODevice::WriteOnly) || out.write(bytes) != bytes.size() || !out.commit()) {
                written = false;
                continue;
            }
        }
        if (addFile(config, reinterpret_cast<const unsigned char *>(QFile::encodeName(path).constData())))
            ++added;
    }
    if (!added)
        return written ? -3 : -2;
    // ("Segoe UI Web (West European)" is how Microsoft's pages name the web
    // copy of the font; a page that declares that name with @font-face keeps
    // its own, since a page's @font-face comes before any system font of
    // the same name. A page that names "Segoe UI" first gets OST Sans, as it
    // gets Segoe UI where that is installed.)
    static const char alias[]
            = "<?xml version=\"1.0\"?><!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">"
              "<fontconfig>"
              "<alias binding=\"same\"><family>Segoe UI</family><prefer><family>OST Sans</family></prefer></alias>"
              "<alias binding=\"same\"><family>Segoe UI Web (West European)</family>"
              "<prefer><family>OST Sans</family></prefer></alias>"
              "</fontconfig>";
    if (!parseMemory(config, reinterpret_cast<const unsigned char *>(alias), 1))
        return -3;
    return added;
}
#endif
