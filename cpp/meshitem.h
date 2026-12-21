// The only C++ of the app: a QQuickItem that hands to the GPU what Rust
// computed. A picture (the liquidation heat map), over it coloured triangles
// (grid, candles, lines) and over them the footprint's numbers. No logic here.
#pragma once
#include <QtGui/QFont>
#include <QtGui/QImage>
#include <QtGui/QPainter>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>
#include <QtQuick/QSGGeometryNode>
#include <QtQuick/QSGSimpleTextureNode>
#include <QtQuick/QSGTextureMaterial>
#include <QtQuick/QSGVertexColorMaterial>
#include <cstdint>
#include <cstring>
#include <vector>
#include "rust/cxx.h"

struct ChartRoot : public QSGNode {
    QSGGeometryNode *mesh = nullptr;
    QSGSimpleTextureNode *heat = nullptr;
    QSGGeometryNode *text = nullptr;
    QSGTexture *glyphs = nullptr;
    ~ChartRoot() override { delete glyphs; }
};

// Small numbers as pieces of one picture: a row a colour (white, up, down),
// a column a character of CHARS. GW x GH logical px each.
inline constexpr char16_t CHARS[] = u"0123456789,KM+-\u03a3V ";
inline constexpr int GN = 18, GW = 6, GH = 14;

class MeshItem : public QQuickItem {
public:
    explicit MeshItem(QObject *parent = nullptr) : QQuickItem(qobject_cast<QQuickItem *>(parent)) {
        setFlag(ItemHasContents, true);
    }
    virtual void rebuild() {}

    // 12 bytes a vertex: x, y (f32) and r, g, b, a (u8, premultiplied)
    void setMesh(rust::Slice<const std::uint8_t> v) { m_v.assign(v.begin(), v.end()); update(); }
    void setHeat(std::int32_t w, std::int32_t h, rust::Slice<const std::uint8_t> px) {
        m_img = (w > 0 && h > 0 && px.size() == size_t(w) * size_t(h) * 4)
            ? QImage(px.data(), w, h, w * 4, QImage::Format_RGBA8888_Premultiplied).copy() : QImage();
        m_imgNew = true;
        update();
    }
    // triangles of 16 bytes a vertex: x, y, u, v (f32)
    void setText(rust::Slice<const std::uint8_t> v) { m_t.assign(v.begin(), v.end()); update(); }
    // where the picture goes, and which part of it (already clipped)
    void setHeatRect(double x, double y, double w, double h, double sx, double sy, double sw, double sh) {
        m_dst = QRectF(x, y, w, h); m_src = QRectF(sx, sy, sw, sh); update();
    }
    double dpr() const { return window() ? window()->effectiveDevicePixelRatio() : 1.0; }
    bool onScreen() const { return window() && window()->isExposed(); }

protected:
    void updatePolish() override { rebuild(); }
    void geometryChange(const QRectF &a, const QRectF &b) override { QQuickItem::geometryChange(a, b); polish(); }
    void itemChange(ItemChange c, const ItemChangeData &d) override { QQuickItem::itemChange(c, d); if (c == ItemSceneChange && d.window) polish(); }

    QSGNode *updatePaintNode(QSGNode *old, UpdatePaintNodeData *) override {
        auto *root = static_cast<ChartRoot *>(old);
        if (!root) {
            root = new ChartRoot;
            root->mesh = new QSGGeometryNode;
            auto *g = new QSGGeometry(QSGGeometry::defaultAttributes_ColoredPoint2D(), 0);
            g->setDrawingMode(QSGGeometry::DrawTriangles);
            g->setVertexDataPattern(QSGGeometry::StreamPattern);
            root->mesh->setGeometry(g);
            auto *m = new QSGVertexColorMaterial;
            m->setFlag(QSGMaterial::Blending, true);
            root->mesh->setMaterial(m);
            root->mesh->setFlags(QSGNode::OwnsGeometry | QSGNode::OwnsMaterial);
            root->appendChildNode(root->mesh);
            m_imgNew = true;
        }
        const bool want = !m_img.isNull() && m_dst.width() > 0 && m_dst.height() > 0;
        if (!want && root->heat) { root->removeChildNode(root->heat); delete root->heat; root->heat = nullptr; m_imgNew = true; }
        if (want) {
            if (!root->heat) {
                root->heat = new QSGSimpleTextureNode;
                root->heat->setOwnsTexture(true);
                root->heat->setFiltering(QSGTexture::Linear);
                m_imgNew = true;
            }
            if (m_imgNew) root->heat->setTexture(window()->createTextureFromImage(m_img, QQuickWindow::TextureHasAlphaChannel));
            root->heat->setRect(m_dst);
            root->heat->setSourceRect(m_src);
            if (!root->heat->parent()) root->prependChildNode(root->heat);
            m_imgNew = false;
        }
        static_assert(sizeof(QSGGeometry::ColoredPoint2D) == 12);
        auto *g = root->mesh->geometry();
        const int n = int(m_v.size() / 12);
        if (g->vertexCount() != n) g->allocate(n);
        if (n) std::memcpy(g->vertexData(), m_v.data(), size_t(n) * 12);
        root->mesh->markDirty(QSGNode::DirtyGeometry);
        if (!root->text && !m_t.empty()) {
            root->glyphs = window()->createTextureFromImage(glyphs(), QQuickWindow::TextureHasAlphaChannel);
            root->text = new QSGGeometryNode;
            auto *tg = new QSGGeometry(QSGGeometry::defaultAttributes_TexturedPoint2D(), 0);
            tg->setDrawingMode(QSGGeometry::DrawTriangles);
            tg->setVertexDataPattern(QSGGeometry::StreamPattern);
            root->text->setGeometry(tg);
            auto *m = new QSGTextureMaterial;
            m->setTexture(root->glyphs);
            m->setFiltering(QSGTexture::Linear);
            m->setFlag(QSGMaterial::Blending, true);
            root->text->setMaterial(m);
            root->text->setFlags(QSGNode::OwnsGeometry | QSGNode::OwnsMaterial);
            root->appendChildNode(root->text);
        }
        if (root->text) {
            static_assert(sizeof(QSGGeometry::TexturedPoint2D) == 16);
            auto *tg = root->text->geometry();
            const int k = int(m_t.size() / 16);
            if (tg->vertexCount() != k) tg->allocate(k);
            if (k) std::memcpy(tg->vertexData(), m_t.data(), size_t(k) * 16);
            root->text->markDirty(QSGNode::DirtyGeometry);
        }
        return root;
    }

private:
    QImage glyphs() const {
        const double k = dpr();
        QImage img(qRound(GN * GW * k), qRound(3 * GH * k), QImage::Format_RGBA8888_Premultiplied);
        img.fill(Qt::transparent);
        QPainter p(&img);
        p.scale(img.width() / double(GN * GW), img.height() / double(3 * GH));
        QFont f(QStringLiteral("CaskaydiaCove NF")); f.setPixelSize(10); f.setWeight(QFont::DemiBold);
        p.setFont(f);
        const QColor c[3] = {QColor(0xe4, 0xe8, 0xe6), QColor(0, 0xff, 0xb7), QColor(0xff, 0x8f, 0x8f)};
        for (int r = 0; r < 3; r++) { p.setPen(c[r]); for (int i = 0; i < GN; i++) p.drawText(QRectF(i * GW, r * GH, GW, GH), Qt::AlignCenter | Qt::TextDontClip, QString(QChar(CHARS[i]))); }
        return img;
    }
    std::vector<std::uint8_t> m_t;
    std::vector<std::uint8_t> m_v;
    QImage m_img;
    bool m_imgNew = false;
    QRectF m_dst, m_src;
};
