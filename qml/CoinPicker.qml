// The chosen coin of Liquidaciones and Flujo; a tap unfolds the search.
import QtQuick
import HyperV

Item {
    id: p
    required property var win
    property bool open: false
    height: 44; implicitWidth: 150
    z: open ? 10 : 0
    Rectangle {
        anchors.fill: parent; radius: 22; color: tap.pressed ? Theme.highest : Theme.card
        Coin { id: c; x: 8; anchors.verticalCenter: parent.verticalCenter; width: 28; base: p.win.coin }
        T { anchors { left: c.right; leftMargin: 8; right: arrow.left; verticalCenter: parent.verticalCenter } text: p.win.coin; font.bold: true; elide: Text.ElideRight }
        Sym { id: arrow; anchors.right: parent.right; anchors.rightMargin: 8; height: parent.height; text: "expand_more"; color: Theme.fgDim }
        MouseArea { id: tap; anchors.fill: parent; onClicked: p.open = !p.open }
    }
    onOpenChanged: if (open) { q.text = ""; q.input.forceActiveFocus() } else q.input.focus = false
    Rectangle {
        visible: p.open
        y: 50; width: Math.min(300, p.parent.width); height: 400; radius: 22; color: Theme.high
        MouseArea { anchors.fill: parent }
        Field { id: q; x: 8; y: 8; width: parent.width - 16; hint: "Moneda"; onDone: if (text !== "" && names.model.length) p.pick(names.model[0]) }
        ListView {
            id: names
            anchors { fill: parent; topMargin: 58; margins: 8 }
            clip: true
            model: p.open ? JSON.parse(Market.view("coins", JSON.stringify({ q: q.text }))) : []
            delegate: Rectangle {
                id: r
                required property string modelData
                width: names.width; height: 46; radius: 14; color: t.pressed ? Theme.highest : "transparent"
                Coin { id: rc; x: 8; width: 28; anchors.verticalCenter: parent.verticalCenter; base: r.modelData }
                T { anchors { left: rc.right; leftMargin: 10; verticalCenter: parent.verticalCenter } text: r.modelData }
                MouseArea { id: t; anchors.fill: parent; onClicked: p.pick(r.modelData) }
            }
        }
    }
    function pick(n) { win.chooseCoin(n); open = false }
}
