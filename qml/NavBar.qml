// The views: a pill below, or one at the left on its side, as far from the
// edge as the coin's pill is from the top. "Más" opens a sheet with the rest.
import QtQuick
import HyperV

Item {
    id: nav
    required property var win
    property bool upright: true
    property bool more: false
    readonly property var views: [["chart", "Gráfico", "candlestick_chart"], ["list", "Lista", "star"], ["ranking", "Ranking", "format_list_numbered"], ["map", "Mapa", "grid_view"], ["more", "Más", "apps"]]
    Rectangle {
        id: pill
        x: Theme.edge; y: nav.upright ? 6 : Theme.edge
        width: nav.width - (nav.upright ? 2 * Theme.edge : Theme.edge + 6)
        height: nav.height - y - Theme.edge
        radius: Math.min(width, height) / 2; color: Theme.card
        MouseArea { anchors.fill: parent }
        Grid {
            readonly property real pad: 8
            x: nav.upright ? pad : 0; y: nav.upright ? 0 : pad
            columns: nav.upright ? 5 : 1
            Repeater {
                model: nav.views
                Item {
                    id: b
                    required property var modelData
                    readonly property bool on: modelData[0] === "more" ? nav.more || !nav.views.some(v => v[0] === nav.win.view) : !nav.more && nav.win.view === modelData[0]
                    width: nav.upright ? (pill.width - 16) / 5 : pill.width; height: nav.upright ? pill.height : (pill.height - 16) / 5
                    Rectangle { anchors.horizontalCenter: parent.horizontalCenter; y: (parent.height - 46) / 2; width: 56; height: 28; radius: 14; color: b.on ? Theme.up : tap.pressed ? Theme.highest : "transparent"
                        Sym { anchors.centerIn: parent; text: b.modelData[2]; font.pixelSize: 21; filled: b.on; color: b.on ? "#000000" : Theme.fgDim } }
                    T { anchors.horizontalCenter: parent.horizontalCenter; y: (parent.height - 46) / 2 + 30; text: b.modelData[1]; font.pixelSize: 11; color: b.on ? Theme.fg : Theme.fgDim }
                    MouseArea { id: tap; anchors.fill: parent; onClicked: if (b.modelData[0] === "more") nav.more = !nav.more; else { nav.more = false; nav.win.go(b.modelData[0]) } }
                }
            }
        }
    }
}
