// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Small native helpers cxx-qt-lib has no binding for.
#include <QtCore/QLocale>
#include <QtCore/QMimeData>
#include <QtCore/QThread>
#include <QtGui/QClipboard>
#include <QtGui/QGuiApplication>
#include <cstdint>
#include <cstring>

// Qt's GUI objects (the clipboard, windows, items) belong to the GUI
// thread. Every Rust caller is on it (cxx-qt invokables, qt.queue
// closures); a call from any other thread is refused instead of racing
// the event loop (docs/security/unsafe-audit.md).
static bool onGuiThread()
{
    const auto *app = QCoreApplication::instance();
    return app && QThread::currentThread() == app->thread();
}

// Put `text` on the clipboard with an HTML form, as Teams copies links
// (the HTML carries the name the link reads as).
#include <QtCore/QVariant>
#include <QtGui/QWindow>

/// Close every open popup (Popup, Menu, Dialog, ToolTip...) in every
/// window, but those whose `keepOnMasking` property is true: a meeting's
/// masking now hides more than before, and what they show was copied from
/// the views as they were (TASK-0642). How many closed. The Qt thread.
extern "C" int ost_close_popups_for_masking() noexcept
{
    int closed = 0;
    const auto windows = QGuiApplication::topLevelWindows();
    for (QWindow *w : windows) {
        const auto all = w->findChildren<QObject *>();
        for (QObject *o : all) {
            if (!o->inherits("QQuickPopup") || !o->property("opened").toBool())
                continue;
            if (o->property("keepOnMasking").toBool())
                continue;
            if (QMetaObject::invokeMethod(o, "close"))
                ++closed;
        }
    }
    return closed;
}

extern "C" void ost_set_clipboard(const char *text, const char *html) noexcept
{
    if (!onGuiThread())
        return;
    auto *mime = new QMimeData;
    mime->setText(QString::fromUtf8(text));
    if (html && *html)
        mime->setHtml(QString::fromUtf8(html));
    QGuiApplication::clipboard()->setMimeData(mime);
}

#include <QtGui/QImage>

// Put the picture in `path` on the clipboard (Report a problem's
// screenshot, to paste into the GitHub issue). Whether it could be read.
extern "C" bool ost_set_clipboard_image(const char *path) noexcept
{
    if (!onGuiThread())
        return false;
    QImage image(QString::fromUtf8(path));
    if (image.isNull())
        return false;
    QGuiApplication::clipboard()->setImage(image);
    return true;
}

// Save the clipboard's picture as a PNG at `path` (pasting a screenshot
// into Report a problem). Whether there was one.
extern "C" bool ost_save_clipboard_image(const char *path) noexcept
{
    if (!onGuiThread())
        return false;
    const QImage image = QGuiApplication::clipboard()->image();
    return !image.isNull() && image.save(QString::fromUtf8(path), "PNG");
}

#include <QtCore/QMimeData>

// A picture pasted into the compose box: when the clipboard holds a
// picture and no text, save it as a PNG at `path` and give its size.
// 1 saved, 0 no picture to paste (text goes in as text), -1 a picture
// that couldn't be read or saved.
extern "C" int ost_save_clipboard_picture(const char *path, int *width, int *height) noexcept
{
    if (!onGuiThread())
        return -1;
    const QMimeData *mime = QGuiApplication::clipboard()->mimeData();
    if (!mime || !mime->hasImage() || mime->hasText())
        return 0;
    const QImage image = qvariant_cast<QImage>(mime->imageData());
    if (!path || !width || !height)
        return -1;
    if (image.isNull() || !image.save(QString::fromUtf8(path), "PNG"))
        return -1;
    *width = image.width();
    *height = image.height();
    return 1;
}

// The picture at `path` scaled to fit `side` x `side`, as RGBA bytes into
// `out` (room for `cap`), its size in `width` / `height`. Whether it could
// be read.
extern "C" bool ost_image_rgba(const char *path, int side, unsigned char *out, size_t cap, int *width,
                               int *height) noexcept
{
    if (!path || !out || !width || !height || side <= 0)
        return false;
    QImage image(QString::fromUtf8(path));
    if (image.isNull())
        return false;
    image = image.scaled(side, side, Qt::KeepAspectRatio, Qt::SmoothTransformation)
                    .convertToFormat(QImage::Format_RGBA8888);
    const size_t need = size_t(image.width()) * size_t(image.height()) * 4;
    if (need > cap)
        return false;
    for (int y = 0; y < image.height(); ++y)
        memcpy(out + size_t(y) * size_t(image.width()) * 4, image.constScanLine(y), size_t(image.width()) * 4);
    *width = image.width();
    *height = image.height();
    return true;
}

#include <QtGui/QFont>
#include <QtGui/QFontMetricsF>
#include <QtGui/QIcon>
#include <QtGui/QImage>
#include <QtGui/QImageReader>
#include <QtGui/QPainter>
#include <QtGui/QPixmap>
#include <QtGui/QWindow>

// A person's or group chat's cached picture as the round avatar Teams draws
// (TASK-0853): the picture scaled to `size` square and filled into a circle
// with antialiased edges, transparent outside, saved as PNG to `dst`. An
// avatar then shows it with a plain Image, decoded at once: on the first
// frame on every renderer (a Canvas drew it a moment later, with initials
// meanwhile). Any thread (QImage and QPainter on an image are). False when
// the picture doesn't decode or the PNG can't be written.
extern "C" bool ost_round_picture(const char *src, const char *dst, int size) noexcept
{
    if (!src || !dst || size <= 0 || size > 1024)
        return false;
    QImageReader reader(QString::fromUtf8(src));
    reader.setAutoTransform(true);
    const QImage in = reader.read();
    if (in.isNull())
        return false;
    QImage out(size, size, QImage::Format_ARGB32_Premultiplied);
    out.fill(Qt::transparent);
    {
        QPainter p(&out);
        p.setRenderHint(QPainter::Antialiasing);
        p.setRenderHint(QPainter::SmoothPixmapTransform);
        p.setPen(Qt::NoPen);
        p.setBrush(QBrush(in.scaled(size, size, Qt::IgnoreAspectRatio, Qt::SmoothTransformation)));
        p.drawEllipse(QRectF(0, 0, size, size));
    }
    return out.save(QString::fromUtf8(dst), "PNG");
}

// Teams' taskbar badge (Windows' overlay on the taskbar button, measured
// on winpc, 2026-11-08): a 16 px overlay on the 24 px icon, bottom-right.
// With anything unread it is the count on a #C42B1C circle in white
// (Windows' numeric badge: 1-99, then "99+"); with nothing unread it is
// your presence glyph in a white ring (Away #EAA300, Busy and Do not
// disturb #C50F1F). OST draws the same overlay into its window icon at
// each size, so taskbars that show a window's own icon (KDE via
// xdg-toplevel-icon, X11 via _NET_WM_ICON) show it as Teams' does.
static QImage ost_badged_icon(const QImage &logo, int size, int count, const QString &kind)
{
    QImage img(size, size, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);
    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing);
    p.setRenderHint(QPainter::SmoothPixmapTransform);
    // Windows sets the 16 px overlay 1.33 px past the 24 px icon's
    // bottom-right corner (measured at 150%: 24 px circle, 36 px icon):
    // the logo takes 22.67/24 of the canvas, the overlay the corner.
    const qreal logoSize = size * 22.67 / 24.0;
    p.drawImage(QRectF(0, 0, logoSize, logoSize), logo);
    const qreal d = size * 16.0 / 24.0;
    if (count > 0) {
        const QString text = count > 99 ? QStringLiteral("99+") : QString::number(count);
        QFont f(QStringLiteral("OST Sans"));
        f.setPixelSize(qMax(6, qRound(d * 0.56)));
        f.setWeight(QFont::Normal);
        const qreal tw = QFontMetricsF(f).horizontalAdvance(text);
        const qreal w = qMax(d, tw + d * 0.5);
        const QRectF r(size - w, size - d, w, d);
        p.setPen(Qt::NoPen);
        p.setBrush(QColor(0xC4, 0x2B, 0x1C));
        p.drawRoundedRect(r, d / 2, d / 2);
        p.setPen(Qt::white);
        p.setFont(f);
        p.drawText(r, Qt::AlignCenter, text);
    } else if (!kind.isEmpty() && kind != QLatin1String("unknown")) {
        QColor ink(0x61, 0x61, 0x61);
        if (kind == QLatin1String("available"))
            ink = QColor(0x13, 0xA1, 0x0E);
        else if (kind == QLatin1String("away"))
            ink = QColor(0xEA, 0xA3, 0x00);
        else if (kind == QLatin1String("busy") || kind == QLatin1String("dnd"))
            ink = QColor(0xC5, 0x0F, 0x1F);
        else if (kind == QLatin1String("oof"))
            ink = QColor(0xC2, 0x39, 0xB3);
        // The white ring, then the glyph inside it, tinted.
        const QRectF outer(size - d, size - d, d, d);
        p.setPen(Qt::NoPen);
        p.setBrush(Qt::white);
        p.drawEllipse(outer);
        const qreal ring = qMax(1.0, d / 16.0);
        const int g = qMax(1, int(d - 2 * ring));
        QImageReader reader(QStringLiteral(":/qt/qml/com/ost/desktop/assets/icons/presence-%1-16.svg").arg(kind));
        reader.setScaledSize(QSize(g, g));
        QImage glyph = reader.read();
        if (!glyph.isNull()) {
            glyph = glyph.convertToFormat(QImage::Format_ARGB32_Premultiplied);
            QPainter gp(&glyph);
            gp.setCompositionMode(QPainter::CompositionMode_SourceIn);
            gp.fillRect(glyph.rect(), ink);
            gp.end();
            p.drawImage(QPointF(size - d + ring, size - d + ring), glyph);
        }
    }
    p.end();
    return img;
}

extern "C" void ost_set_taskbar_badge(int count, const char *kind) noexcept
{
    if (!onGuiThread())
        return;
    static const QImage logo(QStringLiteral(":/qt/qml/com/ost/desktop/assets/logo.png"));
    if (logo.isNull())
        return;
    const QString k = QString::fromUtf8(kind ? kind : "");
    QIcon icon;
    for (int size : {16, 22, 24, 32, 48, 64, 96, 128, 256})
        icon.addPixmap(QPixmap::fromImage(ost_badged_icon(logo, size, count, k)));
    QGuiApplication::setWindowIcon(icon);
    for (QWindow *w : QGuiApplication::topLevelWindows())
        w->setIcon(icon);
#ifdef OST_TEST_HARNESS
    // OST_DUMP_BADGE=<dir> (test-harness builds): save the 24 and 64 px
    // icons (diagnostics).
    const QByteArray dump = qgetenv("OST_DUMP_BADGE");
    if (!dump.isEmpty()) {
        for (int size : {24, 64})
            ost_badged_icon(logo, size, count, k)
                    .save(QStringLiteral("%1/badge-%2-%3-%4.png")
                                  .arg(QString::fromLocal8Bit(dump))
                                  .arg(count)
                                  .arg(k)
                                  .arg(size));
    }
#endif
}

#include <QtCore/QStringList>
#include <QtGui/QDesktopServices>

// Settings ▸ Files and links ▸ "Always open web links in:": every http(s)
// link that reaches QDesktopServices (a web view's external link) goes to
// the backend's openWebLink, which starts the chosen browser. QML opens
// links through backend.openExternal, never QDesktopServices.
//
// Defense in depth for issue #34: Qt has no catch-all handler, so every
// other scheme this desktop would start an app for (file:, network
// shares, the custom schemes installed apps registered; newline-separated
// in `refused`, link_gate.rs) gets the backend's refuseLink, which logs
// and drops it instead of handing it to xdg-open.
extern "C" void ost_install_link_handler(QObject *backend, const char *refused) noexcept
{
    if (!onGuiThread())
        return;
    QDesktopServices::setUrlHandler(QStringLiteral("http"), backend, "openWebLink");
    QDesktopServices::setUrlHandler(QStringLiteral("https"), backend, "openWebLink");
    const QStringList schemes = QString::fromUtf8(refused ? refused : "").split(QLatin1Char('\n'), Qt::SkipEmptyParts);
    for (const QString &scheme : schemes)
        QDesktopServices::setUrlHandler(scheme, backend, "refuseLink");
}

// A translation language ("de", "fr-ca", "sr-latn") as Teams lists it under
// Settings ▸ General ▸ Translation: its usual locale named in itself and in
// English, as "Deutsch (Deutschland)\tGerman (Germany)". 0 (nothing
// written) when the locale data doesn't know the language.
extern "C" size_t ost_language_display(const char *code, char *out, size_t cap) noexcept
{
    const QString c = QString::fromUtf8(code);
    const QStringList parts = c.split(QLatin1Char('-'));
    // A second part must be a script or a region (not "chs").
    if (parts.size() > 2 || (parts.size() == 2 && parts[1].size() != 2 && parts[1].size() != 4))
        return 0;
    const QLocale loc(c);
    if (loc.language() == QLocale::C || loc.language() == QLocale::AnyLanguage)
        return 0;
    if (QLocale::languageToCode(loc.language()) != parts[0].toLower())
        return 0;
    // The language's plain name: the locale's own may be a dialect's
    // ("American English", "français canadien"); the plain one is the
    // shortest of the language's locale names inside it ("English",
    // "français"), never another dialect ("Vlaams" for Nederlands).
    const QString own = loc.nativeLanguageName();
    QString native = own;
    for (const QLocale &l : QLocale::matchingLocales(loc.language(), loc.script(), QLocale::AnyTerritory)) {
        const QString n = l.nativeLanguageName();
        if (!n.isEmpty() && n.size() < native.size() && own.contains(n, Qt::CaseInsensitive))
            native = n;
    }
    if (!native.isEmpty())
        native[0] = native[0].toUpper();
    const QString nativeRegion = loc.nativeTerritoryName();
    const QString english = QLocale::languageToString(loc.language());
    const QString region = QLocale::territoryToString(loc.territory());
    if (native.isEmpty() || english.isEmpty())
        return 0;
    const QString text = native
            + (nativeRegion.isEmpty() ? QString() : QStringLiteral(" (") + nativeRegion + QLatin1Char(')'))
            + QLatin1Char('\t') + english
            + (region.isEmpty() ? QString() : QStringLiteral(" (") + region + QLatin1Char(')'));
    const QByteArray b = text.toUtf8();
    if (size_t(b.size()) >= cap)
        return 0;
    memcpy(out, b.constData(), size_t(b.size()));
    return size_t(b.size());
}

// Quit the application (Teams' Save and restart and Sign out: main.rs
// starts OST again, or removes a signed-out account's profile). exit(), not
// quit(): Qt 6's quit() first asks every window to close, and the main
// window's close only hides it while "keep running" is on, so the app
// never quit.
extern "C" void ost_quit_application() noexcept
{
    if (!onGuiThread())
        return;
    QGuiApplication::exit(0);
}

#include <QtCore/QSocketNotifier>
#include <cerrno>
#include <csignal>
#include <fcntl.h>
#include <unistd.h>

// SIGTERM, SIGINT and SIGHUP (a session logging out, systemctl stopping
// OST's scope, kill <pid>, Ctrl+C in a terminal) quit OST as its own Quit
// does, so the teardown after the event loop runs (TASK-0864): web views
// and profiles close while QML can take Chromium's replies, a signed-out
// account's web storage is wiped, an added account's profile removed, the
// instance socket released, and Qt WebEngine ends its zygote and renderers
// and writes its cookies and storage. Killed outright, OST skipped all of
// it. A second signal while quitting ends OST at once, as the signal's
// default does.
static int quitPipe[2] = {-1, -1};
static volatile sig_atomic_t quitSignalled = 0;

extern "C" void ostQuitSignalHandler(int sig)
{
    if (quitSignalled) {
        // Async-signal-safe: back to the default action, which ends OST.
        std::signal(sig, SIG_DFL);
        std::raise(sig);
        return;
    }
    quitSignalled = 1;
    const int saved = errno;
    const char byte = 1;
    // Async-signal-safe: one byte to a non-blocking pipe the GUI thread
    // watches (a full pipe already has a quit pending).
    [[maybe_unused]] const auto written = ::write(quitPipe[1], &byte, 1);
    errno = saved;
}

extern "C" bool ost_quit_on_signals() noexcept
{
    if (!onGuiThread())
        return false;
    if (quitPipe[0] >= 0)
        return true;
    if (::pipe2(quitPipe, O_CLOEXEC | O_NONBLOCK) != 0)
        return false;
    auto *notifier = new QSocketNotifier(quitPipe[0], QSocketNotifier::Read, QCoreApplication::instance());
    QObject::connect(notifier, &QSocketNotifier::activated, notifier, [notifier] {
        char buf[16];
        while (::read(quitPipe[0], buf, sizeof buf) > 0) { }
        notifier->setEnabled(false);
        QGuiApplication::exit(0);
    });
    struct sigaction action {};
    action.sa_handler = ostQuitSignalHandler;
    sigemptyset(&action.sa_mask);
    action.sa_flags = SA_RESTART;
    for (const int sig : {SIGTERM, SIGINT, SIGHUP})
        sigaction(sig, &action, nullptr);
    return true;
}

#include <QtCore/QMargins>
#include <QtCore/QPointer>
#include <QtCore/QTimer>
#include <QtGui/QMouseEvent>
#include <QtGui/QScreen>
#include <QtGui/QSurfaceFormat>
#include <QtGui/qguiapplication_platform.h>
#include <cstdint>
#include <cstdlib>
#include <dlfcn.h>

// Teams' notification banners (its "custom notifications" window, measured
// on winpc 2026-11-15): a 372-wide window flush with the screen's left or
// right edge and 90 px from the top or bottom of its work area, in the
// corner Settings ▸ Notifications ▸ Position on the screen picks. On X11
// OST moves its banner window there. A Wayland client can't place its own
// windows; there the window becomes a wlr-layer-shell surface anchored to
// that corner, through KDE's LayerShellQt when it is installed (its 6.x
// library, loaded at run time, so OST doesn't need it to build or run).
namespace {
struct LayerShell
{
    void *(*get)(QWindow *);
    void (*setAnchors)(void *, int);
    void (*setMargins)(void *, const QMargins &);
    void (*setLayer)(void *, int);
    void (*setKeyboardInteractivity)(void *, int);
    void (*setActivateOnShow)(void *, bool);
    void (*setScope)(void *, const QString &);
    // (Optional: older LayerShellQt may lack them.)
    void (*setExclusiveZone)(void *, int32_t);
    void (*setScreenConfiguration)(void *, int);
    // (LayerShellQt 6.6: an explicit output, and not the active one.)
    void (*setScreen)(void *, QScreen *);
    void (*setWantsToBeOnActiveScreen)(void *, bool);
};

// GNOME's compositor has no layer shell.
bool gnome_family()
{
    const QByteArray d = qgetenv("XDG_CURRENT_DESKTOP").toLower();
    return d.contains("gnome") || d.contains("unity") || d.contains("pantheon");
}

// The Wayland globals the banners need, read through one registry of our own
// on a queue of our own, through libwayland-client's exported calls (already
// loaded by Qt's Wayland plugin). A registry's resource on the compositor's
// side lives until the client disconnects, so it's made once for the process
// and kept: whether the compositor offers wlr-layer-shell
// (zwlr_layer_shell_v1), and KDE Plasma's output order (kde_output_order_v1),
// kept current from its events.
struct WlRegistryListener
{
    void (*global)(void *, void *, uint32_t, const char *, uint32_t);
    void (*global_remove)(void *, void *, uint32_t);
};
struct WlMessage
{
    const char *name;
    const char *signature;
    const void **types;
};
struct WlInterface
{
    const char *name;
    int version;
    int method_count;
    const WlMessage *methods;
    int event_count;
    const WlMessage *events;
};
struct OutputOrderListener
{
    void (*output)(void *, void *, const char *);
    void (*done)(void *, void *);
};
const void *wl_no_types[] = {nullptr};
const WlMessage output_order_requests[] = {{"destroy", "", wl_no_types}};
const WlMessage output_order_events[] = {{"output", "s", wl_no_types}, {"done", "", wl_no_types}};
const WlInterface output_order_interface = {"kde_output_order_v1", 1, 1, output_order_requests, 2, output_order_events};
struct WaylandGlobals
{
    void *display = nullptr;
    void *queue = nullptr;
    void *output_order = nullptr;
    bool layer_shell = false;
    // The outputs in KDE's order as of its last "done", and those named since.
    QStringList order, order_pending;
    int (*dispatch_queue_pending)(void *, void *) = nullptr;
    void *(*marshal_constructor_versioned)(void *, uint32_t, const void *, uint32_t, ...) = nullptr;
    int (*add_listener)(void *, void (**)(void), void *) = nullptr;
};
const OutputOrderListener output_order_listener {
        [](void *data, void *, const char *output) {
            if (output)
                static_cast<WaylandGlobals *>(data)->order_pending.append(QString::fromUtf8(output));
        },
        [](void *data, void *) {
            auto *g = static_cast<WaylandGlobals *>(data);
            g->order = g->order_pending;
            g->order_pending.clear();
        },
};
const WlRegistryListener globals_listener {
        [](void *data, void *registry, uint32_t name, const char *interface, uint32_t) {
            auto *g = static_cast<WaylandGlobals *>(data);
            if (!interface)
                return;
            if (std::strcmp(interface, "zwlr_layer_shell_v1") == 0)
                g->layer_shell = true;
            if (std::strcmp(interface, output_order_interface.name) == 0 && !g->output_order) {
                // wl_registry.bind is request 0: (name, interface name, version, new_id).
                g->output_order = g->marshal_constructor_versioned(registry, 0, &output_order_interface, 1, name,
                                                                   output_order_interface.name, 1, nullptr);
                if (g->output_order)
                    g->add_listener(g->output_order,
                                    reinterpret_cast<void (**)(void)>(
                                            const_cast<OutputOrderListener *>(&output_order_listener)),
                                    g);
            }
        },
        [](void *, void *, uint32_t) {
            // (A global went away: an output; KDE's order names what's left.)
        },
};
// Null off Wayland, or where libwayland-client's calls aren't there.
WaylandGlobals *wayland_globals()
{
    static WaylandGlobals *globals = []() -> WaylandGlobals * {
#if QT_CONFIG(wayland)
        auto *wa = qGuiApp ? qGuiApp->nativeInterface<QNativeInterface::QWaylandApplication>() : nullptr;
        void *display = wa ? static_cast<void *>(wa->display()) : nullptr;
        if (!display)
            return nullptr;
        void *lib = dlopen("libwayland-client.so.0", RTLD_NOW | RTLD_NOLOAD);
        if (!lib)
            lib = dlopen("libwayland-client.so.0", RTLD_NOW);
        if (!lib)
            return nullptr;
        auto create_queue = reinterpret_cast<void *(*)(void *)>(dlsym(lib, "wl_display_create_queue"));
        auto create_wrapper = reinterpret_cast<void *(*)(void *)>(dlsym(lib, "wl_proxy_create_wrapper"));
        auto set_queue = reinterpret_cast<void (*)(void *, void *)>(dlsym(lib, "wl_proxy_set_queue"));
        auto marshal_constructor = reinterpret_cast<void *(*)(void *, uint32_t, const void *, ...)>(
                dlsym(lib, "wl_proxy_marshal_constructor"));
        auto roundtrip_queue = reinterpret_cast<int (*)(void *, void *)>(dlsym(lib, "wl_display_roundtrip_queue"));
        auto wrapper_destroy = reinterpret_cast<void (*)(void *)>(dlsym(lib, "wl_proxy_wrapper_destroy"));
        auto queue_destroy = reinterpret_cast<void (*)(void *)>(dlsym(lib, "wl_event_queue_destroy"));
        const void *registry_interface = dlsym(lib, "wl_registry_interface");
        auto *g = new WaylandGlobals;
        g->display = display;
        g->dispatch_queue_pending
                = reinterpret_cast<int (*)(void *, void *)>(dlsym(lib, "wl_display_dispatch_queue_pending"));
        g->marshal_constructor_versioned = reinterpret_cast<void *(*)(void *, uint32_t, const void *, uint32_t, ...)>(
                dlsym(lib, "wl_proxy_marshal_constructor_versioned"));
        g->add_listener
                = reinterpret_cast<int (*)(void *, void (**)(void), void *)>(dlsym(lib, "wl_proxy_add_listener"));
        if (!create_queue || !create_wrapper || !set_queue || !marshal_constructor || !roundtrip_queue
            || !wrapper_destroy || !queue_destroy || !registry_interface || !g->dispatch_queue_pending
            || !g->marshal_constructor_versioned || !g->add_listener) {
            delete g;
            return nullptr;
        }
        g->queue = create_queue(display);
        void *wrapper = create_wrapper(display);
        if (!g->queue || !wrapper) {
            if (wrapper)
                wrapper_destroy(wrapper);
            if (g->queue)
                queue_destroy(g->queue);
            delete g;
            return nullptr;
        }
        set_queue(wrapper, g->queue);
        // wl_display.get_registry is request 1; its new_id argument is null.
        void *registry = marshal_constructor(wrapper, 1, registry_interface, nullptr);
        wrapper_destroy(wrapper);
        if (!registry) {
            queue_destroy(g->queue);
            delete g;
            return nullptr;
        }
        g->add_listener(registry,
                        reinterpret_cast<void (**)(void)>(const_cast<WlRegistryListener *>(&globals_listener)), g);
        // The globals, then the bound output order's first list. Kept for the
        // process (the registry and the order object stay on our queue).
        roundtrip_queue(display, g->queue);
        roundtrip_queue(display, g->queue);
        return g;
#else
        return nullptr;
#endif
    }();
    return globals;
}

// Whether the Wayland compositor offers wlr-layer-shell. A compositor without
// it (Weston, WSLg's) would make every "layer" window an ordinary one that it
// focuses when mapped: a banner that steals the keyboard.
bool compositor_has_layer_shell()
{
    const WaylandGlobals *g = wayland_globals();
    return g && g->layer_shell;
}

// The desktop's primary output on KDE Plasma (Wayland): the first output its
// kde_output_order_v1 names (System Settings' "Primary"; Qt doesn't read it,
// so QGuiApplication::primaryScreen() is just the first output there). The
// order's events that Qt's event thread has read since are applied first (the
// order can change); empty where the compositor doesn't offer it.
QString kde_primary_output()
{
    WaylandGlobals *g = wayland_globals();
    if (!g)
        return {};
    g->dispatch_queue_pending(g->display, g->queue);
    return g->order.isEmpty() ? QString() : g->order.first();
}

// KWin (it alone offers kde_output_order_v1, whatever the session says it
// is) gives an on-demand layer surface the keyboard when it asks to be
// activated, as Teams' toast takes it on Ctrl+Alt+T.
bool compositor_is_kwin()
{
    const WaylandGlobals *g = wayland_globals();
    return g && g->output_order;
}

// Whether the desktop names a primary output, as Windows has the primary
// monitor Teams puts its toasts on: X11 (RandR's primary) and KDE Plasma on
// Wayland (its output order). Hyprland, sway and the other wlroots
// compositors have none.
bool desktop_has_primary()
{
    if (!QGuiApplication::platformName().startsWith(QLatin1String("wayland")))
        return true;
    return !kde_primary_output().isEmpty();
}

// The screen for Teams' toasts, as Teams uses Windows' primary monitor:
// RandR's primary on X11 (Qt's primaryScreen()), KDE Plasma's primary (its
// output order) on Wayland. On a Wayland compositor with no primary output
// the banner's output is left unset (`*compositor` true, null returned), so
// the compositor places it as it places the desktop's own notifications
// (mako, swaync and dunst leave theirs unset too: usually the focused
// output; issue #401), unless Settings ▸ Notifications pins one there
// (`pinned`, an output's name). Only where LayerShellQt can't leave the
// output unset (`can_unset` false) does the leftmost output (then the
// topmost) stand in. `rule` names the rule that picked it.
QScreen *banner_screen(const QString &pinned, bool can_unset, bool *compositor, QString *rule)
{
    *compositor = false;
    if (!QGuiApplication::platformName().startsWith(QLatin1String("wayland"))) {
        *rule = QStringLiteral("X11's primary output");
        return QGuiApplication::primaryScreen();
    }
    const QString kde = kde_primary_output();
    if (!kde.isEmpty())
        for (QScreen *sc : QGuiApplication::screens())
            if (sc && sc->name() == kde) {
                *rule = QStringLiteral("KDE's primary output");
                return sc;
            }
    QString unplugged;
    if (!pinned.isEmpty()) {
        for (QScreen *sc : QGuiApplication::screens())
            if (sc && sc->name() == pinned) {
                *rule = QStringLiteral("pinned in Settings");
                return sc;
            }
        unplugged = QStringLiteral("; pinned %1 isn't connected").arg(pinned);
    }
    if (can_unset) {
        *compositor = true;
        *rule = QStringLiteral("no primary output") + unplugged;
        return nullptr;
    }
    QScreen *left = nullptr;
    for (QScreen *sc : QGuiApplication::screens()) {
        if (!sc)
            continue;
        const QPoint p = sc->geometry().topLeft(), q = left ? left->geometry().topLeft() : QPoint();
        if (!left || p.x() < q.x() || (p.x() == q.x() && p.y() < q.y()))
            left = sc;
    }
    *rule = QStringLiteral("leftmost output: this LayerShellQt can't leave it to the compositor") + unplugged;
    return left;
}

// The banner's last placement as ost_banner_place logged it ("banner
// output: ..."), for the harness and the log.
QByteArray &banner_output_line()
{
    static QByteArray line;
    return line;
}

// LayerShellQt, where the compositor has a layer shell: never on GNOME
// (and its relatives), even with the library installed, or every window
// made a layer-shell surface (the banner, Sharing control bar, Annotate)
// would never show there; nor where the compositor offers none.
const LayerShell *layer_shell()
{
    if (gnome_family())
        return nullptr;
    if (QGuiApplication::platformName().startsWith(QLatin1String("wayland")) && !compositor_has_layer_shell())
        return nullptr;
    static LayerShell ls {};
    static const bool ok = [] {
        void *lib = dlopen("libLayerShellQtInterface.so.6", RTLD_NOW | RTLD_GLOBAL);
        if (!lib)
            return false;
        auto sym = [lib](const char *name) { return dlsym(lib, name); };
        ls.get = reinterpret_cast<void *(*)(QWindow *)>(sym("_ZN12LayerShellQt6Window3getEP7QWindow"));
        ls.setAnchors = reinterpret_cast<void (*)(void *, int)>(
                sym("_ZN12LayerShellQt6Window10setAnchorsE6QFlagsINS0_6AnchorEE"));
        ls.setMargins = reinterpret_cast<void (*)(void *, const QMargins &)>(
                sym("_ZN12LayerShellQt6Window10setMarginsERK8QMargins"));
        ls.setLayer = reinterpret_cast<void (*)(void *, int)>(sym("_ZN12LayerShellQt6Window8setLayerENS0_5LayerE"));
        ls.setKeyboardInteractivity = reinterpret_cast<void (*)(void *, int)>(
                sym("_ZN12LayerShellQt6Window24setKeyboardInteractivityENS0_21KeyboardInteractivityE"));
        ls.setActivateOnShow
                = reinterpret_cast<void (*)(void *, bool)>(sym("_ZN12LayerShellQt6Window17setActivateOnShowEb"));
        ls.setScope = reinterpret_cast<void (*)(void *, const QString &)>(
                sym("_ZN12LayerShellQt6Window8setScopeERK7QString"));
        ls.setExclusiveZone
                = reinterpret_cast<void (*)(void *, int32_t)>(sym("_ZN12LayerShellQt6Window16setExclusiveZoneEi"));
        ls.setScreenConfiguration = reinterpret_cast<void (*)(void *, int)>(
                sym("_ZN12LayerShellQt6Window22setScreenConfigurationENS0_19ScreenConfigurationE"));
        ls.setScreen
                = reinterpret_cast<void (*)(void *, QScreen *)>(sym("_ZN12LayerShellQt6Window9setScreenEP7QScreen"));
        ls.setWantsToBeOnActiveScreen = reinterpret_cast<void (*)(void *, bool)>(
                sym("_ZN12LayerShellQt6Window26setWantsToBeOnActiveScreenEb"));
        return ls.get && ls.setAnchors && ls.setMargins && ls.setLayer && ls.setKeyboardInteractivity
                && ls.setActivateOnShow && ls.setScope;
    }();
    return ok ? &ls : nullptr;
}

QWindow *window_titled(const char *title)
{
    if (!title)
        return nullptr;
    const QString t = QString::fromUtf8(title);
    for (QWindow *w : QGuiApplication::allWindows())
        if (w && w->title() == t)
            return w;
    return nullptr;
}

// X11: the window you were typing in when a banner took the keyboard, given
// the keyboard back when the banner lets it go. Qt moves the keyboard to a
// window itself (SetInputFocus) only when it takes it from one of that
// window's transients, and the banner is the main window's transient only
// while it holds the keyboard (NotificationBanners.qml; issue #401), which
// ends as it lets go; otherwise Qt asks the window manager
// (_NET_ACTIVE_WINDOW), which still counts the main window as active (the
// banner is override-redirect) and does nothing, so the keys went nowhere.
// Moving the keyboard between our own windows while one of them holds it is
// ours to do (ICCCM 4.1.7).
QPointer<QWindow> &banner_keys_from()
{
    static QPointer<QWindow> from;
    return from;
}
void x11_give_keyboard(QWindow *to, QWindow *from)
{
#if QT_CONFIG(xcb)
    auto *x11 = qGuiApp ? qGuiApp->nativeInterface<QNativeInterface::QX11Application>() : nullptr;
    xcb_connection_t *c = x11 ? x11->connection() : nullptr;
    void *lib = c ? dlopen("libxcb.so.1", RTLD_NOW | RTLD_NOLOAD) : nullptr;
    if (!lib)
        return;
    struct XcbCookie
    {
        unsigned int sequence;
    };
    struct XcbInputFocusReply
    {
        uint8_t response_type;
        uint8_t revert_to;
        uint16_t sequence;
        uint32_t length;
        uint32_t focus;
    };
    struct XcbQueryTreeReply
    {
        uint8_t response_type;
        uint8_t pad0;
        uint16_t sequence;
        uint32_t length;
        uint32_t root;
        uint32_t parent;
    };
    auto get_input_focus = reinterpret_cast<XcbCookie (*)(xcb_connection_t *)>(dlsym(lib, "xcb_get_input_focus"));
    auto get_input_focus_reply = reinterpret_cast<XcbInputFocusReply *(*)(xcb_connection_t *, XcbCookie, void **)>(
            dlsym(lib, "xcb_get_input_focus_reply"));
    auto query_tree = reinterpret_cast<XcbCookie (*)(xcb_connection_t *, uint32_t)>(dlsym(lib, "xcb_query_tree"));
    auto query_tree_reply = reinterpret_cast<XcbQueryTreeReply *(*)(xcb_connection_t *, XcbCookie, void **)>(
            dlsym(lib, "xcb_query_tree_reply"));
    auto set_input_focus = reinterpret_cast<XcbCookie (*)(xcb_connection_t *, uint8_t, uint32_t, uint32_t)>(
            dlsym(lib, "xcb_set_input_focus"));
    auto flush = reinterpret_cast<int (*)(xcb_connection_t *)>(dlsym(lib, "xcb_flush"));
    if (!get_input_focus || !get_input_focus_reply || !query_tree || !query_tree_reply || !set_input_focus || !flush)
        return;
    // Only while the keyboard is still the banner's, or nobody's (None 0,
    // PointerRoot 1, or the root window it reverts to when the banner
    // unmaps first): Qt's focus window is null too when you switched to
    // another application, and that switch stands.
    const uint32_t banner = from ? static_cast<uint32_t>(from->winId()) : 0;
    XcbInputFocusReply *r = get_input_focus_reply(c, get_input_focus(c), nullptr);
    const uint32_t now = r ? r->focus : 0;
    std::free(r);
    uint32_t root = 0;
    if (now > 1 && now != banner) {
        XcbQueryTreeReply *t = query_tree_reply(c, query_tree(c, static_cast<uint32_t>(to->winId())), nullptr);
        root = t ? t->root : 0;
        std::free(t);
    }
    if (now > 1 && now != banner && now != root) {
        qInfo("banner keyboard: left where it went (window 0x%x)", now);
        return;
    }
    // (revert to the parent, as Qt's own; the current server time)
    set_input_focus(c, 2, static_cast<uint32_t>(to->winId()), 0);
    flush(c);
#else
    Q_UNUSED(to);
    Q_UNUSED(from);
#endif
}

} // namespace

// How OST can place its banner window: 2 on X11 (it moves it), 1 on
// Wayland with a layer shell, 0 where it can't (then the desktop's own
// notifications are used).
// OST's windows are opaque (TASK-0860): their surfaces ask for no alpha
// channel, so the compositor gets XRGB and nothing an item draws with
// alpha below 255 shows the desktop through. Asked for nothing (-1), Mesa's
// GL on KDE Wayland gave every window ARGB8888 (test-infra's window grab,
// 2026-12-17), and a compositor that ignores opaque regions (Randy's
// MacBook's) blends such a surface over the wallpaper. A window with a
// translucent colour keeps its alpha: QQuickWindow::setColor asks for 8 bits
// for a colour that isn't opaque (the banners, the share border, the
// annotation overlay, the sharing control bar, the call monitor suggestion:
// their color is "transparent"). Before the QGuiApplication exists, as Qt
// wants for the default format.
#include "wayland_decorations.h"

extern "C" void ost_opaque_surfaces() noexcept
{
    QSurfaceFormat f = QSurfaceFormat::defaultFormat();
    f.setAlphaBufferSize(0);
    QSurfaceFormat::setDefaultFormat(f);
    // Qt's Wayland EGL windows still ask for 8 bits of alpha wherever Qt
    // could draw a window's decoration itself (qwaylandeglwindow.cpp: "if
    // (mDisplay->supportsWindowDecoration()) fmt.setAlphaBufferSize(8)"), and
    // it can on every compositor unless told not to: the scan read alpha 8
    // on KDE Wayland and sway with the default format at 0 (2026-12-17). Where
    // the compositor answers a window's request for server-side decorations
    // with them (KWin, sway; asked as Qt asks, wayland_decorations.h), Qt's
    // own are never drawn, so they're turned off there; OST's main window
    // draws its own title bar, and its other windows keep the compositor's.
    // Where it leaves them to the client (GNOME's Mutter, labwc set to
    // client), or can't be asked, Qt keeps drawing them, with their alpha. A
    // value already set stays.
    if (qEnvironmentVariableIsEmpty("QT_WAYLAND_DISABLE_WINDOWDECORATION")
        && ost_wayland_decorations::compositor_decorates_windows())
        qputenv("QT_WAYLAND_DISABLE_WINDOWDECORATION", "1");
}

// The window titled `title`'s surface alpha bits as committed (its actual
// format once created; -2 when there's no such window): the harness checks
// opaque windows commit none and the overlays 8 (TASK-0860).
extern "C" int ost_window_alpha_bits(const char *title) noexcept
{
    if (!onGuiThread())
        return -2;
    QWindow *w = window_titled(title);
    if (!w)
        return -2;
    return w->format().alphaBufferSize();
}

extern "C" int ost_banner_support() noexcept
{
    if (!onGuiThread())
        return 0;
    const QString p = QGuiApplication::platformName();
    if (p == QLatin1String("xcb"))
        return 2;
    if (p.startsWith(QLatin1String("wayland")) && !gnome_family() && layer_shell())
        return 1;
    return 0;
}

// The keyboard for OST's layer-shell windows (TASK-1085, TASK-0802): none as
// they appear, on-demand only while the pointer is over them, for a moment
// after a touch or pen press on them (they bring no pointer), and while one
// holds the keyboard until the pointer leaves it. A compositor focuses an
// on-demand layer surface as it maps (KWin; Hyprland, which kept it until a
// click elsewhere: the sharing control bar took what you typed in another
// window at every share start), and wlroots compositors give one the
// keyboard for a click on it, so a click or tap in it still types there.
// Known limit: Hyprland and sway also give it the keyboard as the pointer
// moves over it, so letters typed elsewhere meanwhile go to it.
//
// The rule, as a function of its state (bits) and an event, so a unit test
// can run it without a compositor (window_tool.rs).
enum LayerKeysBit : std::uint8_t {
    LayerKeysOver = 1,    // the pointer is over it
    LayerKeysActive = 2,  // it holds the keyboard
    LayerKeysPressed = 4, // a touch or pen press, until it is active or 1 s has passed
};
enum LayerKeysEvent : std::uint8_t {
    LayerKeysEnter = 0,
    LayerKeysLeave = 1,
    LayerKeysActivated = 2,
    LayerKeysDeactivated = 3,
    LayerKeysHidden = 4, // hidden or prepared again: shows next time without the keyboard
    LayerKeysTouchOrPen = 5,
    LayerKeysPressOver = 6,
    LayerKeysMousePress = 7, // a press of the person's own mouse in it
};
extern "C" unsigned ost_layer_keys_step(unsigned state, int event) noexcept
{
    switch (event) {
    case LayerKeysEnter:
        return state | LayerKeysOver;
    case LayerKeysLeave:
        // None as the pointer goes, also while it holds the keyboard: none
        // gives the keyboard back to the window that had it (sway,
        // Hyprland), where a click there may not (Hyprland with
        // follow_mouse 2 keeps an on-demand layer surface's keyboard
        // through clicks in other windows; 2026-12-24).
        return 0;
    case LayerKeysActivated:
        return (state | LayerKeysActive) & ~unsigned(LayerKeysPressed);
    case LayerKeysDeactivated:
        return state & ~unsigned(LayerKeysActive);
    case LayerKeysHidden:
        return 0;
    case LayerKeysTouchOrPen:
        return state & LayerKeysActive ? state : state | LayerKeysPressed;
    case LayerKeysPressOver:
        return state & ~unsigned(LayerKeysPressed);
    case LayerKeysMousePress:
        // The pointer is over it, also when no Enter has said so since it
        // let go of the keyboard under a resting pointer (a hold ended, or
        // hidden and shown again there): a click in a banner's reply field
        // isn't left at none until the pointer leaves and comes back.
        return state | LayerKeysOver;
    default:
        return state;
    }
}
// The event for a mouse press from Qt::MouseEventSource: only a real one.
// A press Qt makes from a touch or pen press nobody took has no Leave to
// follow it (the touch or pen rule's 1 s applies there); -1: none.
extern "C" int ost_layer_keys_press_event(int source) noexcept
{
    return source == Qt::MouseEventNotSynthesized ? int(LayerKeysMousePress) : -1;
}
// Its keyboard interactivity: 2 on-demand, 0 none.
extern "C" int ost_layer_keys_mode(unsigned state) noexcept
{
    return state & (LayerKeysOver | LayerKeysActive | LayerKeysPressed) ? 2 : 0;
}

namespace {
struct LayerKeysWatch : QObject
{
    QObject *target;
    void *surface;
    unsigned state = 0;
    int mode = 0;
    // The press the 1 s timer is for: a hide or a later press makes an
    // earlier timer stale (the timer dies with this watcher, which dies
    // with the window).
    unsigned press = 0;
    LayerKeysWatch(QObject *t, void *s)
        : QObject(t)
        , target(t)
        , surface(s)
    {
        setObjectName(QStringLiteral("ost-layer-keys"));
    }
    // The banner's hold (ost_banner_keys): 1 exclusive while Ctrl+Alt+T
    // holds the keyboard on wlroots, 2 while it holds it on KWin; 0: the rule.
    int hold = 0;
    void step(int event)
    {
        state = ost_layer_keys_step(state, event);
        apply();
    }
    void apply()
    {
        const int m = hold ? hold : ost_layer_keys_mode(state);
        if (m == mode)
            return;
        mode = m;
        const LayerShell *ls = surface ? layer_shell() : nullptr;
        if (ls)
            ls->setKeyboardInteractivity(surface, m); // 2 OnDemand, 0 None
        if (auto *w = qobject_cast<QWindow *>(target))
            w->requestUpdate();
    }
    bool eventFilter(QObject *o, QEvent *e) override
    {
        if (o != target)
            return false;
        switch (e->type()) {
        case QEvent::Enter:
            step(LayerKeysEnter);
            break;
        case QEvent::Leave:
            step(LayerKeysLeave);
            break;
        case QEvent::FocusIn:
            step(LayerKeysActivated);
            break;
        case QEvent::FocusOut:
            step(LayerKeysDeactivated);
            break;
        case QEvent::Hide:
            ++press;
            hold = 0;
            step(LayerKeysHidden);
            break;
        case QEvent::MouseButtonPress:
            if (const int ev = ost_layer_keys_press_event(static_cast<QMouseEvent *>(e)->source()); ev >= 0)
                step(ev);
            break;
        case QEvent::TouchBegin:
        case QEvent::TabletPress:
            step(LayerKeysTouchOrPen);
            QTimer::singleShot(1000, this, [this, p = ++press] {
                if (p == press)
                    step(LayerKeysPressOver);
            });
            break;
        default:
            break;
        }
        return false;
    }
};

// `w`'s watcher, made once (a window prepared again keeps its own, reset).
// `w`'s watcher, or null.
LayerKeysWatch *layer_keys_of(QObject *w)
{
    // (By name: the watcher has no Q_OBJECT, so no findChild<LayerKeysWatch *>;
    // nothing else uses the name.)
    return w ? static_cast<LayerKeysWatch *>(
                       w->findChild<QObject *>(QStringLiteral("ost-layer-keys"), Qt::FindDirectChildrenOnly))
             : nullptr;
}

LayerKeysWatch *layer_keys_watch(QObject *w, void *s)
{
    LayerKeysWatch *k = layer_keys_of(w);
    if (k) {
        k->surface = s;
        k->state = 0;
        k->mode = 0;
        k->hold = 0;
        ++k->press;
        return k;
    }
    k = new LayerKeysWatch(w, s);
    w->installEventFilter(k);
    return k;
}

// Map `s` (`w`'s layer surface) without the keyboard; a window that takes
// no input (Qt::WindowTransparentForInput: the share border) keeps none.
void layer_keys_by_hover(QWindow *w, void *s)
{
    const LayerShell *ls = layer_shell();
    ls->setKeyboardInteractivity(s, 0); // KeyboardInteractivityNone
    if (!w->flags().testFlag(Qt::WindowTransparentForInput))
        layer_keys_watch(w, s);
}
} // namespace

// Ready the window titled `title` before it is first shown: it appears
// without taking focus; on Wayland it becomes a layer-shell surface above
// windows that takes the keyboard only when clicked (the quick reply).
extern "C" bool ost_banner_prepare(const char *title) noexcept
{
    if (!onGuiThread())
        return false;
    QWindow *w = window_titled(title);
    if (!w || w->isVisible())
        return false;
    // X11: appear without taking focus from the window you're in.
    w->setProperty("_q_showWithoutActivating", true);
    const LayerShell *ls = layer_shell();
    if (!ls || !QGuiApplication::platformName().startsWith(QLatin1String("wayland")))
        return false;
    void *s = ls->get(w);
    if (!s)
        return false;
    // Above full-screen windows too: Teams 26334's toast shows over a
    // full-screen window on the primary monitor (testpc2, 2026-12-12), and
    // KWin keeps the top layer under one.
    ls->setLayer(s, 3); // LayerOverlay
    // No keyboard as it appears (a compositor focuses an on-demand layer
    // surface as it maps: KWin, Hyprland), on-demand while the pointer is
    // over it, so a click in Send a quick reply takes the keyboard
    // (layer_keys_by_hover); Ctrl+Alt+T holds it (ost_banner_keys).
    layer_keys_by_hover(w, s);
    ls->setActivateOnShow(s, false);
    ls->setScope(s, QStringLiteral("ost-notifications"));
    return true;
}

// Let the banner window titled `title` take the keyboard (`on`: Ctrl+Alt+T,
// a click in Send a quick reply) or refuse it again (Wayland layer shell);
// `exclusive` when Ctrl+Alt+T asked (TASK-0802).
// On X11, the window it took the keyboard from gets it back as it lets go,
// unless the keyboard has gone elsewhere already (a click in another
// window, a switch to another application).
extern "C" void ost_banner_keys(const char *title, bool on, bool exclusive) noexcept
{
    if (!onGuiThread())
        return;
    QWindow *w = window_titled(title);
    if (QGuiApplication::platformName() == QLatin1String("xcb")) {
        QWindow *focus = QGuiApplication::focusWindow();
        if (on) {
            if (focus && focus != w)
                banner_keys_from() = focus;
            return;
        }
        QWindow *back = banner_keys_from();
        banner_keys_from() = nullptr;
        if (back && back->isVisible() && (!focus || focus == w))
            x11_give_keyboard(back, w);
        return;
    }
    const LayerShell *ls = layer_shell();
    if (!ls || !QGuiApplication::platformName().startsWith(QLatin1String("wayland")))
        return;
    static QPointer<QObject> pressWatch;
    delete pressWatch.data();
    LayerKeysWatch *k = layer_keys_of(w);
    if (!k)
        return;
    // Let go (Escape, dismissed, sent, 5 s without a key, its expiry: the
    // banner's QML): no keyboard, even with the pointer still over it, so the
    // window it came from gets it back.
    if (!on) {
        k->hold = 0;
        k->step(LayerKeysHidden);
        return;
    }
    // A click took it: the rule keeps it while the banner holds it.
    if (!exclusive)
        return;
    // KWin gives an on-demand surface the keyboard when it asks to be
    // activated, as Teams' toast takes it on Ctrl+Alt+T.
    if (compositor_is_kwin()) {
        k->hold = 2;
        k->apply();
        return;
    }
    // wlroots compositors give an on-demand surface the keyboard only for a
    // click on it. Ctrl+Alt+T has no click: the banner is exclusive until it
    // lets go or OST's main window is clicked (then none, and the compositor
    // gives the keyboard back as it would after a click there; exclusive
    // changed while it holds the keyboard gives it back at once: sway,
    // Hyprland, 2026-12-24).
    k->hold = 1;
    k->apply();
    struct PressWatch : QObject
    {
        QWindow *banner;
        PressWatch(QWindow *b)
            : QObject(qApp)
            , banner(b)
        { }
        bool eventFilter(QObject *o, QEvent *e) override
        {
            if (e->type() == QEvent::MouseButtonPress && o != banner && o->isWindowType()) {
                if (LayerKeysWatch *lk = layer_keys_of(banner)) {
                    lk->hold = 0;
                    lk->step(LayerKeysHidden);
                }
                deleteLater();
            }
            return false;
        }
    };
    auto *watch = new PressWatch(w);
    QObject::connect(w, &QObject::destroyed, watch, &QObject::deleteLater);
    qApp->installEventFilter(watch);
    pressWatch = watch;
}

// Put the window titled `title` in `corner` ("BR", "TR", "BL", "TL"),
// `margin` px from the top or bottom of the work area, on the output
// banner_screen picks (`output`: the one Settings pins where the desktop has
// no primary output, else empty).
extern "C" void ost_banner_place(const char *title, const char *corner, int margin, const char *output) noexcept
{
    if (!onGuiThread())
        return;
    QWindow *w = window_titled(title);
    if (!w || !corner)
        return;
    const QByteArray c(corner);
    const bool top = c.startsWith('T'), left = c.endsWith('L');
    const QString pinned = QString::fromUtf8(output ? output : "");
    const bool wayland = QGuiApplication::platformName().startsWith(QLatin1String("wayland"));
    const LayerShell *ls = wayland ? layer_shell() : nullptr;
    // LayerShellQt 6.6 leaves the output to the compositor with
    // setWantsToBeOnActiveScreen, before it with ScreenFromCompositor.
    const bool can_unset = ls && (ls->setWantsToBeOnActiveScreen || ls->setScreenConfiguration);
    // Teams' toasts show in the primary monitor's corner wherever the main
    // window is, and stay there when the window moves to another monitor
    // (Teams 26304 on testpc2 with two monitors, 2026-12-12; issue #401).
    bool compositor = false;
    QString rule;
    QScreen *screen = banner_screen(pinned, can_unset, &compositor, &rule);
    // (Logged when the output it picks changes.)
    QString where = QStringLiteral("none");
    if (compositor)
        where = QStringLiteral("the compositor's choice");
    else if (screen)
        where = screen->name();
    QString calls;
    if (ls) {
        const bool both = ls->setScreen && ls->setWantsToBeOnActiveScreen;
        calls = QStringLiteral("; LayerShellQt 6.6 calls: %1").arg(both ? QStringLiteral("yes") : QStringLiteral("no"));
    }
    const QString line = QStringLiteral("%1 (%2%3)").arg(where, rule, calls);
    if (line.toUtf8() != banner_output_line()) {
        banner_output_line() = line.toUtf8();
        qInfo("banner output: %s", banner_output_line().constData());
    }
    if (QGuiApplication::platformName() == QLatin1String("xcb")) {
        if (!screen)
            screen = w->screen();
        // No screen at all (every output unplugged): nowhere to put it.
        if (!screen)
            return;
        if (w->screen() != screen)
            w->setScreen(screen);
        const QRect area = screen->availableGeometry();
        const int x = left ? area.left() : area.right() + 1 - w->width();
        const int y = top ? area.top() + margin : area.bottom() + 1 - margin - w->height();
        w->setPosition(x, y);
        return;
    }
    // Only a Wayland window has a layer-shell surface to anchor.
    if (!ls)
        return;
    void *s = ls->get(w);
    if (!s)
        return;
    // Its output, read as the surface maps (a banner already showing keeps
    // its output when the main window moves): the compositor's choice where
    // there's no primary output; else the primary (or pinned) one, named
    // to LayerShellQt (6.6: an explicit screen, not the active one, which
    // follows the main window: live on KDE Plasma 2026-12-12), before 6.6
    // the QWindow's screen (ScreenFromQWindow, 0), set before it maps.
    if (compositor) {
        if (ls->setWantsToBeOnActiveScreen)
            ls->setWantsToBeOnActiveScreen(s, true);
        else
            ls->setScreenConfiguration(s, 1); // ScreenFromCompositor
    } else {
        if (ls->setWantsToBeOnActiveScreen)
            ls->setWantsToBeOnActiveScreen(s, false);
        if (ls->setScreen && screen) {
            ls->setScreen(s, screen);
        } else {
            if (screen && !w->isVisible() && w->screen() != screen)
                w->setScreen(screen);
            if (ls->setScreenConfiguration)
                ls->setScreenConfiguration(s, 0);
        }
    }
    // Anchors: top 1, bottom 2, left 4, right 8.
    ls->setAnchors(s, (top ? 1 : 2) | (left ? 4 : 8));
    ls->setMargins(s, QMargins(0, top ? margin : 0, 0, top ? 0 : margin));
}

// The banner's last placement ("DP-2 (KDE's primary output; ...)", "the
// compositor's choice (no primary output; ...)"), empty before the first.
// Valid until the next placement, on the Qt thread.
extern "C" const char *ost_banner_output() noexcept
{
    return banner_output_line().constData();
}

// Whether the desktop names a primary output (desktop_has_primary): where
// it doesn't, Settings offers to pin the banner to one.
extern "C" bool ost_banner_has_primary() noexcept
{
    return !onGuiThread() || desktop_has_primary();
}

// Teams' Sharing control bar: centred at the top of the screen (8 px down,
// 5 minimized) or where it was dragged. On Wayland it becomes a layer-shell
// surface above windows (an app can't place its own windows there); on
// X11 the QML window places itself.
extern "C" bool ost_toolbar_prepare(const char *title) noexcept
{
    if (!onGuiThread())
        return false;
    QWindow *w = window_titled(title);
    if (!w || w->isVisible())
        return false;
    w->setProperty("_q_showWithoutActivating", true);
    const LayerShell *ls = layer_shell();
    if (!ls || !QGuiApplication::platformName().startsWith(QLatin1String("wayland")))
        return false;
    void *s = ls->get(w);
    if (!s)
        return false;
    ls->setLayer(s, 3);        // LayerOverlay: over full-screen windows too
    layer_keys_by_hover(w, s); // its menus' search takes keys when clicked
    ls->setActivateOnShow(s, false);
    ls->setScope(s, QStringLiteral("ost-sharing-control-bar"));
    ls->setAnchors(s, 1); // top, centred
    return true;
}

// `x` < 0: centred; else that far from the screen's left. `y` from its top.
extern "C" void ost_toolbar_place(const char *title, int x, int y) noexcept
{
    if (!onGuiThread())
        return;
    QWindow *w = window_titled(title);
    const LayerShell *ls = layer_shell();
    if (!w || !ls || !QGuiApplication::platformName().startsWith(QLatin1String("wayland")))
        return;
    void *s = ls->get(w);
    if (!s)
        return;
    ls->setAnchors(s, x < 0 ? 1 : (1 | 4));
    ls->setMargins(s, QMargins(x < 0 ? 0 : x, y, 0, 0));
}

#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>

// WindowTool (src/window_tool.rs): the window a QML item is in.
namespace {
QWindow *item_window(void *item)
{
    auto *it = static_cast<QQuickItem *>(item);
    return it ? it->window() : nullptr;
}
} // namespace

// Whether the desktop shows the item's window. On Wayland this is the only
// sign of a minimize (see window_tool.rs): Qt stops treating the window as
// exposed when the compositor suspends it or stops its frame callbacks.
extern "C" bool ost_item_window_exposed(void *item) noexcept
{
    if (!onGuiThread())
        return false;
    QWindow *w = item_window(item);
    return w && w->isVisible() && w->isExposed();
}

// The item's window as it last drew it, its alpha kept (QQuickWindow::grabWindow renders a frame
// and reads it back): saved as a PNG at `path` (when given), and as compact JSON in `out` (`cap`
// bytes) the window's surface format and where the frame's alpha is below 255. A compositor that
// blends an ARGB surface over what's behind it (Randy's, 2026-12-16) shows the desktop through
// every such pixel. Returns the JSON's length, more than `cap` when `out` is too small (nothing
// written), 0 on failure. For the overlap scan's window check (OverlapScan.qml).
#include <QtCore/QHash>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtGui/QSurfaceFormat>
#include <QtQuick/QSGRendererInterface>
#include <algorithm>
#include <climits>
#include <vector>

extern "C" size_t ost_item_window_alpha(void *item, const char *path, char *out, size_t cap) noexcept
{
    if (!onGuiThread())
        return 0;
    auto *w = qobject_cast<QQuickWindow *>(item_window(item));
    if (!w || !w->isExposed())
        return 0;
    const QImage img = w->grabWindow().convertToFormat(QImage::Format_ARGB32);
    if (img.isNull())
        return 0;
    if (path && *path)
        img.save(QString::fromUtf8(path));
    // where: a count per 32 x 32 cell of device pixels
    constexpr int cell = 32;
    qint64 below = 0;
    int minAlpha = 255;
    int x0 = INT_MAX, y0 = INT_MAX, x1 = -1, y1 = -1;
    QHash<qint64, int> cells;
    for (int y = 0; y < img.height(); ++y) {
        const auto *row = reinterpret_cast<const QRgb *>(img.constScanLine(y));
        for (int x = 0; x < img.width(); ++x) {
            const int a = qAlpha(row[x]);
            if (a == 255)
                continue;
            ++below;
            minAlpha = std::min(minAlpha, a);
            x0 = std::min(x0, x);
            y0 = std::min(y0, y);
            x1 = std::max(x1, x);
            y1 = std::max(y1, y);
            ++cells[(qint64(y / cell) << 32) | qint64(x / cell)];
        }
    }
    QJsonObject o;
    o[QStringLiteral("w")] = img.width();
    o[QStringLiteral("h")] = img.height();
    o[QStringLiteral("dpr")] = w->effectiveDevicePixelRatio();
    o[QStringLiteral("below")] = below;
    o[QStringLiteral("minAlpha")] = minAlpha;
    if (below) {
        o[QStringLiteral("box")] = QJsonArray {x0, y0, x1 - x0 + 1, y1 - y0 + 1};
        std::vector<std::pair<int, qint64>> top;
        for (auto it = cells.cbegin(); it != cells.cend(); ++it)
            top.emplace_back(it.value(), it.key());
        std::sort(top.begin(), top.end(), [](const auto &a, const auto &b) { return a.first > b.first; });
        QJsonArray list;
        for (size_t i = 0; i < top.size() && i < 200; ++i)
            list.append(
                    QJsonArray {int(top[i].second & 0xffffffff) * cell, int(top[i].second >> 32) * cell, top[i].first});
        o[QStringLiteral("cells")] = list;
        o[QStringLiteral("cell")] = cell;
    }
    const QSurfaceFormat fmt = w->format();
    QJsonObject f;
    f[QStringLiteral("alphaBufferSize")] = fmt.alphaBufferSize();
    f[QStringLiteral("requestedAlphaBufferSize")] = w->requestedFormat().alphaBufferSize();
    f[QStringLiteral("hasAlpha")] = fmt.hasAlpha();
    f[QStringLiteral("defaultAlphaBuffer")] = QQuickWindow::hasDefaultAlphaBuffer();
    f[QStringLiteral("color")] = w->color().name(QColor::HexArgb);
    f[QStringLiteral("platform")] = QGuiApplication::platformName();
    f[QStringLiteral("graphicsApi")] = w->rendererInterface() ? int(w->rendererInterface()->graphicsApi()) : -1;
    f[QStringLiteral("flags")] = int(w->flags());
    o[QStringLiteral("format")] = f;
    const QByteArray j = QJsonDocument(o).toJson(QJsonDocument::Compact);
    const auto n = size_t(j.size());
    if (!out || n + 1 > cap)
        return n + 1;
    std::memcpy(out, j.constData(), n);
    out[n] = 0;
    return n;
}

#include <QtGui/QMouseEvent>

// A Rectangle's border as it stands, without making it: QML's `border` property creates the
// rectangle's QQuickPen (parented to the rectangle) when first read, and Qt then draws the rectangle
// as opaque (0,0,0,0) whenever its colour goes fully transparent (QTBUG-137166; TASK-0877, the
// overlap scan's own reads). Looks for an existing pen among `obj`'s children and reads its width
// and colour (ARGB). False when there's none: no border was set or read, so none is drawn.
extern "C" bool ost_rect_border(void *obj, double *width, uint32_t *argb) noexcept
{
    if (!onGuiThread() || !obj)
        return false;
    for (QObject *c : static_cast<QObject *>(obj)->children()) {
        if (qstrcmp(c->metaObject()->className(), "QQuickPen") != 0)
            continue;
        *width = c->property("width").toReal();
        *argb = c->property("color").value<QColor>().rgba();
        return true;
    }
    return false;
}

// A pointer move with no button to scene point (x, y) of `item`'s window, logical pixels: the
// mouse resting there, so HoverHandlers and hovered states follow it as they do for a real
// pointer. For the overlap scan's hovered states (OverlapScan.qml hoverAt, TASK-0877). False
// when there's no window.
extern "C" bool ost_item_window_hover(void *item, double x, double y) noexcept
{
    if (!onGuiThread())
        return false;
    auto *w = qobject_cast<QQuickWindow *>(item_window(item));
    if (!w)
        return false;
    const QPointF scene(x, y);
    QMouseEvent e(QEvent::MouseMove, scene, scene, w->mapToGlobal(scene), Qt::NoButton, Qt::NoButton, Qt::NoModifier);
    QCoreApplication::sendEvent(w, &e);
    return true;
}

// Before the item's window first shows: a layer-shell surface on `layer`
// (2 top, 3 overlay) that doesn't take the keyboard as it appears, only
// for a click on it (layer_keys_by_hover). False without a layer shell (X11, GNOME):
// the window is left as it is.
extern "C" bool ost_item_layer_prepare(void *item, const char *scope, int layer) noexcept
{
    if (!onGuiThread())
        return false;
    QWindow *w = item_window(item);
    if (!w || w->isVisible())
        return false;
    if (!QGuiApplication::platformName().startsWith(QLatin1String("wayland")) || gnome_family())
        return false;
    const LayerShell *ls = layer_shell();
    if (!ls)
        return false;
    void *s = ls->get(w);
    if (!s)
        return false;
    ls->setLayer(s, layer == 3 ? 3 : 2);
    layer_keys_by_hover(w, s);
    ls->setActivateOnShow(s, false);
    ls->setScope(s, QString::fromUtf8(scope ? scope : "ost"));
    w->setProperty("_ost_layer", true);
    return true;
}

// Anchor the item's layer-shell window: `anchors` top 1, bottom 2, left 4,
// right 8; the margins from those edges of the work area.
extern "C" void ost_item_layer_place(void *item, int anchors, int left, int top, int right, int bottom) noexcept
{
    if (!onGuiThread())
        return;
    QWindow *w = item_window(item);
    const LayerShell *ls = layer_shell();
    if (!w || !ls || !w->property("_ost_layer").toBool())
        return;
    void *s = ls->get(w);
    if (!s)
        return;
    ls->setAnchors(s, anchors);
    ls->setMargins(s, QMargins(left, top, right, bottom));
}

// An overlay surface over a given place: exclusive zone -1 (against the
// output's edges, ignoring panels) and the QWindow's screen as its output
// (LayerShellQt's ScreenFromQWindow, 0), where LayerShellQt has them.
extern "C" void ost_item_layer_overlay(void *item) noexcept
{
    if (!onGuiThread())
        return;
    QWindow *w = item_window(item);
    const LayerShell *ls = layer_shell();
    if (!w || !ls || !w->property("_ost_layer").toBool())
        return;
    void *s = ls->get(w);
    if (!s)
        return;
    if (ls->setExclusiveZone)
        ls->setExclusiveZone(s, -1);
    if (ls->setScreenConfiguration)
        ls->setScreenConfiguration(s, 0);
}

#include <QtGui/QRegion>

// Annotate's window (Teams' annotation entity: transparent, frameless,
// always on top, the whole screen): on Wayland a layer-shell surface on
// the overlay layer anchored to every edge, which takes the keyboard only
// for a click on it (layer_keys_by_hover).
extern "C" bool ost_overlay_prepare(const char *title) noexcept
{
    if (!onGuiThread())
        return false;
    QWindow *w = window_titled(title);
    if (!w || w->isVisible())
        return false;
    w->setProperty("_q_showWithoutActivating", true);
    const LayerShell *ls = layer_shell();
    if (!ls || !QGuiApplication::platformName().startsWith(QLatin1String("wayland")))
        return false;
    void *s = ls->get(w);
    if (!s)
        return false;
    ls->setLayer(s, 3); // LayerOverlay
    layer_keys_by_hover(w, s);
    ls->setActivateOnShow(s, false);
    ls->setScope(s, QStringLiteral("ost-annotation"));
    ls->setAnchors(s, 1 | 2 | 4 | 8);
    ls->setMargins(s, QMargins());
    return true;
}

// Where the window titled `title` takes the pointer: only (x, y, w, h), or
// everywhere when w or h is 0 (Whiteboard's click-through mode).
extern "C" void ost_window_input_region(const char *title, int x, int y, int w, int h) noexcept
{
    if (!onGuiThread())
        return;
    QWindow *win = window_titled(title);
    if (!win)
        return;
    win->setMask(w > 0 && h > 0 ? QRegion(x, y, w, h) : QRegion());
}

// For development: with OST_QML_DIR set (a checkout's desktop/qml), QML
// files load from there instead of the compiled-in module, so a QML change
// can be tried without rebuilding. Assets and shaders resolve beside them,
// falling back to the compiled-in ones when the checkout has no such file.
//
// Every one of the module's QML files must come from the same place: a
// file loaded from qrc runs its ahead-of-time compiled code against objects
// made from the disk copy (another type with the same name), which crashed
// at startup (TASK-0364/0374). The module's own type loads name its files
// as qrc:///qt/qml/… as well as qrc:/qt/qml/…, so the match is on the
// scheme and path, not the URL's spelling.
#include <QtCore/QDir>
#include <QtCore/QFile>
#include <QtQml/QQmlAbstractUrlInterceptor>
#include <QtQml/QQmlEngine>

namespace {
class QmlDirInterceptor : public QQmlAbstractUrlInterceptor
{
public:
    explicit QmlDirInterceptor(const QString &dir)
        : m_qml(QDir(dir).absolutePath())
        , m_root(QDir(m_qml + QStringLiteral("/..")).absolutePath())
    { }
    QUrl intercept(const QUrl &url, DataType type) override
    {
        static const QString module = QStringLiteral("/qt/qml/com/ost/desktop/");
        if (type == QmlFile || type == JavaScriptFile) {
            if (url.scheme() != QLatin1String("qrc"))
                return url;
            const QString path = url.path();
            if (!path.startsWith(module + QStringLiteral("qml/")))
                return url;
            const QString file = m_qml + QLatin1Char('/') + path.mid(module.size() + 4);
            return QFile::exists(file) ? QUrl::fromLocalFile(file) : url;
        }
        // A file the disk QML names beside it (../assets/…, ../shaders/…)
        // that the checkout doesn't have: the compiled-in one.
        if (type == UrlString && url.isLocalFile()) {
            const QString file = QDir::cleanPath(url.toLocalFile());
            if (file.startsWith(m_root + QLatin1Char('/')) && !file.startsWith(m_qml + QLatin1Char('/'))
                && !QFile::exists(file)) {
                QUrl q;
                q.setScheme(QStringLiteral("qrc"));
                q.setPath(module + file.mid(m_root.size() + 1));
                if (QFile::exists(QLatin1Char(':') + q.path()))
                    return q;
            }
        }
        return url;
    }

private:
    QString m_qml;
    QString m_root;
};
} // namespace

extern "C" void ost_dev_qml_dir(void *engine, const char *dir) noexcept
{
    if (!engine || !dir || !*dir)
        return;
    static_cast<QQmlEngine *>(engine)->addUrlInterceptor(new QmlDirInterceptor(QString::fromUtf8(dir)));
}

// QQmlApplicationEngine's file selector, dropped (TASK-0667). Its URL
// interceptor sends every URL the QML type loader resolves through
// QFileSelector, which looks in the resources for "+<selector>/" variants
// of each file. OST has none, and under Qt 6.12 the lookups were 5% of
// start-up (TASK-0654's profile, on the type loader's thread). Deleting the
// selector removes its interceptor (its destructor does); other
// interceptors (ost_dev_qml_dir's) are kept.
//
// The engine makes its selector on its first load (Qt 6.10 to 6.12), so
// a one-line object is loaded first, and dropped, to have it made.
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/QQmlFileSelector>

extern "C" void ost_drop_file_selector(void *engine) noexcept
{
    if (!engine)
        return;
    auto *e = static_cast<QQmlApplicationEngine *>(engine);
    auto selectors = e->findChildren<QQmlFileSelector *>(Qt::FindDirectChildrenOnly);
    if (selectors.isEmpty()) {
        e->loadData(QByteArrayLiteral("import QtQml\nQtObject {}"));
        const auto made = e->rootObjects();
        for (QObject *o : made)
            delete o;
        selectors = e->findChildren<QQmlFileSelector *>(Qt::FindDirectChildrenOnly);
    }
    const qsizetype before = e->urlInterceptors().size();
    for (QQmlFileSelector *s : selectors)
        delete s;
    if (selectors.isEmpty() || e->urlInterceptors().size() >= before)
        qWarning("QML file selector not removed (%d found); type loading keeps checking for +selector files",
                 int(selectors.size()));
}

// Development (test-harness builds): a crash (SIGSEGV, SIGBUS, SIGFPE,
// SIGILL, SIGABRT) writes the native stack and the QML/JavaScript stack to
// stderr before the process dies as it would have (TASK-0518: two harness
// runs crashed with nothing in their logs and no core). Best effort: the
// JavaScript stack is read from the crashed process (it allocates), after
// the native one is out.
#if defined(__linux__) && defined(__GLIBC__)
#include <QtQml/QJSEngine>
#include <csignal>
#include <cstdio>
#include <execinfo.h>
#include <unistd.h>
extern "C" Q_DECL_IMPORT char *qt_v4StackTraceForEngine(void *executionEngine);
namespace {
void *g_crashEngine = nullptr;
void writeAll(const char *s, size_t n)
{
    while (n > 0) {
        const ssize_t w = ::write(2, s, n);
        if (w <= 0)
            return;
        s += w;
        n -= size_t(w);
    }
}
void crashTrace(int sig)
{
    char head[64];
    const int n = std::snprintf(head, sizeof head, "\nOST crash: signal %d; native stack:\n", sig);
    writeAll(head, n > 0 ? size_t(n) : 0);
    void *frames[64];
    const int depth = ::backtrace(frames, 64);
    ::backtrace_symbols_fd(frames, depth, 2);
    if (g_crashEngine && QThread::isMainThread()) {
        static const char js[] = "QML/JavaScript stack (GUI thread):\n";
        writeAll(js, sizeof js - 1);
        if (char *t = qt_v4StackTraceForEngine(g_crashEngine))
            writeAll(t, std::strlen(t));
        writeAll("\n", 1);
    }
    // (SA_RESETHAND: the signal is raised again with its default action.)
    std::raise(sig);
}
} // namespace
extern "C" void ost_install_crash_trace(void *engine) noexcept
{
    if (engine)
        g_crashEngine = static_cast<QJSEngine *>(engine)->handle();
    struct sigaction sa {};
    sa.sa_handler = crashTrace;
    sigemptyset(&sa.sa_mask);
    sa.sa_flags = SA_RESETHAND | SA_NODEFER;
    for (int s : {SIGSEGV, SIGBUS, SIGFPE, SIGILL, SIGABRT})
        sigaction(s, &sa, nullptr);
}
#else
extern "C" void ost_install_crash_trace(void *) noexcept { }
#endif

// Development (test-harness builds, OST_QML_DEBUG=1): Qt's QML debugging
// services, so qmlprofiler can record where start-up and a chat switch
// spend the GUI thread (TASK-0484): `qmlprofiler -o out.qtd ost-desktop …`
// passes -qmljsdebugger itself. Called before the engine is made.
#include <QtQml/qqmldebug.h>
extern "C" void ost_enable_qml_debugging() noexcept
{
    QQmlDebuggingEnabler::enableDebugging(true);
}

// FluentIcon's pictures ("image://fluent/<name>?c=<colour>&s=<from>,<to>;…"):
// a bundled single-colour Fluent SVG with its #212121 (or currentColor)
// swapped for the wanted colour, then any other colour swaps (a folder's
// colour), drawn here as the item is made. A data: URL would load in the
// background and leave the icon blank for a frame or more (the app bar's
// Chat and Calendar after start), where Teams shows its icons at once.
// Swapping the colour in the SVG text keeps the picture the same on GPU,
// software and offscreen backends.
#include <QtCore/QBuffer>
#include <QtCore/QHash>
#include <QtCore/QMutex>
#include <QtCore/QUrlQuery>
#include <QtQuick/QQuickImageProvider>

namespace {
class FluentIconProvider : public QQuickImageProvider
{
public:
    FluentIconProvider()
        : QQuickImageProvider(QQuickImageProvider::Image)
    { }

    QImage requestImage(const QString &id, QSize *size, const QSize &requestedSize) override
    {
        const qsizetype q = id.indexOf(QLatin1Char('?'));
        const QUrlQuery query(q < 0 ? QString() : id.mid(q + 1));
        QByteArray svg = text(q < 0 ? id : id.left(q));
        if (svg.isEmpty()) {
            if (size)
                *size = QSize();
            return QImage();
        }
        const QByteArray colour = query.queryItemValue(QStringLiteral("c"), QUrl::FullyDecoded).toUtf8();
        if (!colour.isEmpty()) {
            svg.replace("#212121", colour);
            svg.replace("currentColor", colour);
        }
        const QString swaps = query.queryItemValue(QStringLiteral("s"), QUrl::FullyDecoded);
        for (const QString &pair : swaps.split(QLatin1Char(';'), Qt::SkipEmptyParts)) {
            const QStringList p = pair.split(QLatin1Char(','));
            if (p.size() == 2)
                svg.replace(p[0].toUtf8(), p[1].toUtf8());
        }
        QBuffer buffer(&svg);
        buffer.open(QIODevice::ReadOnly);
        QImageReader reader(&buffer, "svg");
        if (requestedSize.width() > 0 && requestedSize.height() > 0)
            reader.setScaledSize(requestedSize);
        const QImage image = reader.read();
        if (size)
            *size = image.size();
        return image;
    }

private:
    // Each icon's SVG text, read from the bundle once.
    QByteArray text(const QString &name)
    {
        QMutexLocker lock(&m_lock);
        const auto it = m_files.constFind(name);
        if (it != m_files.constEnd())
            return *it;
        QFile file(QStringLiteral(":/qt/qml/com/ost/desktop/assets/icons/") + name + QStringLiteral(".svg"));
        const QByteArray t = file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
        if (t.isEmpty())
            qWarning("icon failed: %s", qPrintable(name));
        m_files.insert(name, t);
        return t;
    }

    QMutex m_lock;
    QHash<QString, QByteArray> m_files;
};
} // namespace

extern "C" void ost_add_icon_provider(void *engine) noexcept
{
    if (engine)
        static_cast<QQmlEngine *>(engine)->addImageProvider(QStringLiteral("fluent"), new FluentIconProvider);
}

#include <QtCore/QByteArray>
#include <QtCore/QString>
#include <QtCore/qlogging.h>

// Qt's and QML's own messages (console.log/warn, Qt warnings) as Qt formats
// them ("qml: …"), handed to OST's log sink (main.rs), which takes the
// credentials out before they reach stderr, as its own logs do.
extern "C" void ost_qt_message(int type, const char *text, size_t len) noexcept;

static void ostQtMessageHandler(QtMsgType type, const QMessageLogContext &context, const QString &message)
{
    const QByteArray line = qFormatLogMessage(type, context, message).toUtf8();
    ost_qt_message(static_cast<int>(type), line.constData(), static_cast<size_t>(line.size()));
}

extern "C" void ost_install_qt_message_handler() noexcept
{
    qInstallMessageHandler(ostQtMessageHandler);
}

#include <QtCore/QElapsedTimer>
#include <QtGui/QKeyEvent>
#include <atomic>
#include <cstdint>

// When the user last used OST: a key, a click, a turn of the wheel, a
// touch, the pointer moving over one of its windows. The working set goes
// back to the system once nobody has for a while (mem_trim.rs, TASK-0492).
// (main.rs: Ctrl went down while watched.)
extern "C" void ost_ctrl_pressed() noexcept;

namespace {
QElapsedTimer &inputClock()
{
    static QElapsedTimer clock;
    return clock;
}
std::atomic<qint64> lastInputMs {0};
// Ctrl going down, reported once (ost_watch_ctrl): Ctrl+1 … 9 may be
// about to open a web app pinned there (TASK-0492).
std::atomic<bool> ctrlWatch {false};

class InputWatch : public QObject
{
public:
    bool eventFilter(QObject *, QEvent *event) override
    {
        if (event->type() == QEvent::KeyPress && ctrlWatch.load(std::memory_order_relaxed)) {
            const auto *key = static_cast<QKeyEvent *>(event);
            if (key->key() == Qt::Key_Control && !key->isAutoRepeat() && ctrlWatch.exchange(false))
                ost_ctrl_pressed();
        }
        switch (event->type()) {
        case QEvent::KeyPress:
        case QEvent::MouseButtonPress:
        case QEvent::MouseMove:
        case QEvent::Wheel:
        case QEvent::TouchBegin:
        case QEvent::TabletPress:
            lastInputMs.store(inputClock().elapsed(), std::memory_order_relaxed);
            break;
        default:
            break;
        }
        return false;
    }
};
} // namespace

// Report Ctrl's next press (once) to ost_ctrl_pressed, or stop.
extern "C" void ost_watch_ctrl(bool on) noexcept
{
    ctrlWatch.store(on, std::memory_order_relaxed);
}

// Start watching (once, on the GUI thread, with the application made).
extern "C" void ost_install_input_watch() noexcept
{
    QCoreApplication *app = QCoreApplication::instance();
    if (!app || !onGuiThread() || inputClock().isValid())
        return;
    inputClock().start();
    static InputWatch watch;
    app->installEventFilter(&watch);
}

// Milliseconds since the last input (since the watch started when there
// was none yet), or -1 before it started. Any thread.
extern "C" std::int64_t ost_ms_since_input() noexcept
{
    // (isValid() is set once, on the GUI thread, before any trim asks.)
    if (!inputClock().isValid())
        return -1;
    return inputClock().elapsed() - lastInputMs.load(std::memory_order_relaxed);
}
