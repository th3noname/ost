// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Adding your own video background, as Teams desktop's Add new does: the
// picture must be an image at least 360 px on each side and no more than
// four times as wide as it is tall. It is kept as a JPEG, with a 280 px
// wide JPEG thumbnail for its tile (Teams' <uuid>.jpeg and
// <uuid>_thumb.jpeg). src/video_effects.rs names and lists them.
#include <QtCore/QBuffer>
#include <QtCore/QFile>
#include <QtGui/QImage>
#include <QtGui/QImageReader>

// A saved background is the user's own picture: written owner-only (0600;
// its folder is 0700, video_effects.rs).
static bool save_private_jpeg(const QImage &img, const char *path, int quality)
{
    QFile f(QString::fromUtf8(path));
    if (!f.open(QIODevice::WriteOnly | QIODevice::Truncate, QFileDevice::ReadOwner | QFileDevice::WriteOwner))
        return false;
    return img.save(&f, "JPEG", quality);
}

// 0 added; 1 not an image; 2 the wrong size; 3 couldn't be written.
extern "C" int ost_vfx_import_picture(const char *src, const char *dst, const char *thumb) noexcept
{
    QImageReader reader(QString::fromUtf8(src));
    reader.setAutoTransform(true);
    QImage img = reader.read();
    if (img.isNull())
        return 1;
    const int w = img.width(), h = img.height();
    if (w < 360 || h < 360 || double(w) / double(h) > 4.0)
        return 2;
    // A JPEG has no transparency: what was see-through becomes white.
    if (img.hasAlphaChannel()) {
        QImage flat(img.size(), QImage::Format_RGB32);
        flat.fill(Qt::white);
        QImage src32 = img.convertToFormat(QImage::Format_ARGB32_Premultiplied);
        for (int y = 0; y < flat.height(); ++y) {
            auto *d = reinterpret_cast<QRgb *>(flat.scanLine(y));
            const auto *s = reinterpret_cast<const QRgb *>(src32.constScanLine(y));
            for (int x = 0; x < flat.width(); ++x) {
                const int a = qAlpha(s[x]);
                d[x] = qRgb(qRed(s[x]) + (255 - a), qGreen(s[x]) + (255 - a), qBlue(s[x]) + (255 - a));
            }
        }
        img = flat;
    }
    if (!save_private_jpeg(img, dst, 90))
        return 3;
    QImage small = img.scaledToWidth(280, Qt::SmoothTransformation);
    if (!save_private_jpeg(small, thumb, 90))
        return 3;
    return 0;
}

// Outlook's Graphics pane inserts a stock image as its picture drawn on a
// canvas and taken as a JPEG at quality 0.5, at the picture's own size
// (canvas.toDataURL("image/jpeg", 0.5); captured 2026-11-24). 0 written
// (its size in w and h); 1 not an image; 3 couldn't be written.
extern "C" int ost_picture_to_jpeg(const char *src, const char *dst, int quality, int *w, int *h) noexcept
{
    QImageReader reader(QString::fromUtf8(src));
    QImage img = reader.read();
    if (img.isNull())
        return 1;
    // A canvas starts transparent black, and JPEG keeps what was drawn.
    if (img.hasAlphaChannel()) {
        QImage flat(img.size(), QImage::Format_RGB32);
        flat.fill(Qt::black);
        QImage src32 = img.convertToFormat(QImage::Format_ARGB32_Premultiplied);
        for (int y = 0; y < flat.height(); ++y) {
            auto *d = reinterpret_cast<QRgb *>(flat.scanLine(y));
            const auto *s = reinterpret_cast<const QRgb *>(src32.constScanLine(y));
            for (int x = 0; x < flat.width(); ++x)
                d[x] = qRgb(qRed(s[x]), qGreen(s[x]), qBlue(s[x]));
        }
        img = flat;
    }
    if (w)
        *w = img.width();
    if (h)
        *h = img.height();
    return img.save(QString::fromUtf8(dst), "JPEG", quality) ? 0 : 3;
}

// Style my room's still (TASK-0778, src/style_my_room.rs): the camera's
// RGBA picture scaled to cover out_w x out_h, centred and cut to it, as a
// JPEG in memory (never a file), handed to `sink`. False when it can't be.
extern "C" bool ost_still_to_jpeg(const unsigned char *rgba, int width, int height, int out_w, int out_h, int quality,
                                  void *ctx, void (*sink)(void *, const unsigned char *, size_t)) noexcept
{
    if (!rgba || width <= 0 || height <= 0 || out_w <= 0 || out_h <= 0 || !sink)
        return false;
    const QImage image(rgba, width, height, qsizetype(width) * 4, QImage::Format_RGBA8888);
    const QImage scaled = image.scaled(out_w, out_h, Qt::KeepAspectRatioByExpanding, Qt::SmoothTransformation);
    const QImage cut = scaled.copy((scaled.width() - out_w) / 2, (scaled.height() - out_h) / 2, out_w, out_h)
                               .convertToFormat(QImage::Format_RGB888);
    QByteArray bytes;
    QBuffer buffer(&bytes);
    if (!buffer.open(QIODevice::WriteOnly) || !cut.save(&buffer, "JPEG", quality))
        return false;
    sink(ctx, reinterpret_cast<const unsigned char *>(bytes.constData()), size_t(bytes.size()));
    return true;
}
