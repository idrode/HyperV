// Turns a downloaded logo (PNG or SVG) into a round 128 px PNG. Called from
// a thread of icons.rs; only QImage and QPainter, which allow it.
#pragma once
#include <QtCore/QByteArray>
#include <QtCore/QString>
#include <QtGui/QImage>
#include <QtGui/QPainter>
#include <cstdint>
#include "rust/cxx.h"

inline bool round_icon(rust::Slice<const uint8_t> data, rust::Str path)
{
    constexpr int N = 128;
    QImage src = QImage::fromData(QByteArray(reinterpret_cast<const char *>(data.data()), qsizetype(data.size())));
    if (src.isNull() || src.width() > 4096 || src.height() > 4096) return false;
    src = src.scaled(N, N, Qt::KeepAspectRatio, Qt::SmoothTransformation).convertToFormat(QImage::Format_ARGB32);
    QImage full(N, N, QImage::Format_ARGB32_Premultiplied);
    full.fill(Qt::transparent);
    // a drawing without background: how much of it is empty, and is it dark?
    qint64 solid = 0, light = 0;
    for (int y = 0; y < src.height(); y++) {
        auto line = reinterpret_cast<const QRgb *>(src.constScanLine(y));
        for (int x = 0; x < src.width(); x++)
            if (qAlpha(line[x]) > 128) { solid++; light += qGray(line[x]); }
    }
    if (solid == 0) return false;
    const bool bare = solid < N * N * 0.7;          // a whole disc is 0.785
    {
        QPainter p(&full);
        p.setRenderHint(QPainter::SmoothPixmapTransform);
        QRectF at((N - src.width()) / 2.0, (N - src.height()) / 2.0, src.width(), src.height());
        if (bare) {
            full.fill(light / solid < 90 ? QColor(0xf2, 0xf4, 0xf3) : QColor(0x24, 0x28, 0x27));
            const double m = N * 0.17;              // inside the circle
            at = QRectF(m + at.x() * 0.66, m + at.y() * 0.66, at.width() * 0.66, at.height() * 0.66);
        }
        p.drawImage(at, src);
    }
    QImage out(N, N, QImage::Format_ARGB32_Premultiplied);
    out.fill(Qt::transparent);
    QPainter p(&out);
    p.setRenderHint(QPainter::Antialiasing);
    p.setPen(Qt::NoPen);
    p.setBrush(QBrush(full));
    p.drawEllipse(QRectF(0, 0, N, N));
    p.end();
    return out.save(QString::fromUtf8(path.data(), qsizetype(path.size())), "PNG");
}
