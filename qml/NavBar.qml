// The views: a bar below, or a column at the left on its side. "Más" opens
// a sheet with the rest.
import QtQuick
import HyperV

Rectangle {
    id: nav
    required property var win
    property bool upright: true
    property bool more: false
    color: Theme.bg
    readonly property var views: [["chart", "Gráfico", "candlestick_chart"], ["list", "Lista", "star"], ["ranking", "Ranking", "format_list_numbered"], ["map", "Mapa", "grid_view"], ["more", "Más", "apps"]]
    Rectangle { color: Theme.high; width: nav.upright ? parent.width : 1; height: nav.upright ? 1 : parent.height; x: nav.upright ? 0 : parent.width - 1 }
    Grid {
        anchors.fill: parent
        columns: nav.upright ? 5 : 1
        Repeater {
            model: nav.views
            Item {
                id: b
                required property var modelData
                readonly property bool on: modelData[0] === "more" ? nav.more || !nav.views.some(v => v[0] === nav.win.view) : !nav.more && nav.win.view === modelData[0]
                width: nav.upright ? nav.width / 5 : nav.width; height: nav.upright ? nav.height : nav.height / 5
                Rectangle { anchors.horizontalCenter: parent.horizontalCenter; y: (parent.height - 48) / 2; width: 56; height: 28; radius: 14; color: b.on ? Theme.up : tap.pressed ? Theme.high : "transparent"
                    Sym { anchors.centerIn: parent; text: b.modelData[2]; font.pixelSize: 21; filled: b.on; color: b.on ? "#000000" : Theme.fgDim } }
                T { anchors.horizontalCenter: parent.horizontalCenter; y: (parent.height - 48) / 2 + 31; text: b.modelData[1]; font.pixelSize: 11; color: b.on ? Theme.fg : Theme.fgDim }
                MouseArea { id: tap; anchors.fill: parent; onClicked: if (b.modelData[0] === "more") nav.more = !nav.more; else { nav.more = false; nav.win.go(b.modelData[0]) } }
            }
        }
    }
}
