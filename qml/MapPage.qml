// The 30 with most open interest, sized by it and coloured by what is chosen.
import QtQuick
import HyperV

MarketPage {
    id: page
    view: "map"
    property string metric: "apr"
    args: ({ m: metric, w: area.width, h: area.height })
    Seg { id: seg; x: 12; y: 8; width: parent.width - 24; value: page.metric; options: [["apr", "Funding anual"], ["d1h", "ΔOI 1 h"], ["chg", "Precio 24 h"]]; onChosen: k => page.metric = k }
    Item {
        id: area
        anchors { fill: parent; topMargin: 56; leftMargin: 10; rightMargin: 10; bottomMargin: 8 }
        Repeater {
            model: page.d ? page.d.length : 0
            delegate: Rectangle {
                id: c
                required property int index
                readonly property var i: page.d[index] || ({ n: "", v: "", oi: "", t: 0, r: [0, 0, 0, 0] })
                x: i.r[0] + 2; y: i.r[1] + 2; width: i.r[2] - 4; height: i.r[3] - 4; radius: 12
                readonly property color hue: i.t >= 0 ? Theme.up : Theme.down
                color: Qt.tint(Theme.card, Qt.rgba(hue.r, hue.g, hue.b, 0.06 + Math.abs(i.t) * 0.6))
                border.width: tap.pressed ? 2 : 0; border.color: Theme.fg
                clip: true
                Column {
                    anchors.centerIn: parent
                    T { anchors.horizontalCenter: parent.horizontalCenter; text: c.i.n; font.bold: true; font.pixelSize: Math.max(10, Math.min(26, c.height * 0.36, c.width / Math.max(4.2, c.i.n.length * 0.85))) }
                    T { anchors.horizontalCenter: parent.horizontalCenter; text: c.i.v; font.pixelSize: Math.max(9, Math.min(16, c.height * 0.26, c.width / 6)) }
                    T { anchors.horizontalCenter: parent.horizontalCenter; text: c.i.oi; visible: c.height > 78 && c.width > 80; font.pixelSize: 11; color: Theme.fgDim }
                }
                MouseArea { id: tap; anchors.fill: parent; onClicked: page.win.openCoin(c.i.n) }
            }
        }
    }
}
