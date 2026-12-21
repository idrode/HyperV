// A pill with a text. `sure`: it asks for a second tap within 3 s.
import QtQuick
import HyperV

Rectangle {
    id: b
    property string text
    property string icon
    property bool main: false
    property string sure
    property bool armed: false
    signal clicked()
    height: 44; radius: 22; implicitWidth: row.implicitWidth + 32
    opacity: enabled ? 1 : 0.4
    color: armed ? "#ffd166" : main ? Theme.up : tap.pressed ? Theme.highest : Theme.high
    Row {
        id: row
        anchors.centerIn: parent; spacing: 7
        Sym { visible: b.icon !== ""; text: b.icon; font.pixelSize: 19; height: t.height; color: t.color }
        T { id: t; text: b.armed ? b.sure : b.text; font.pixelSize: 14; font.bold: b.main || b.armed; color: b.main || b.armed ? "#000000" : Theme.fg }
    }
    Timer { running: b.armed; interval: 3000; onTriggered: b.armed = false }
    MouseArea { id: tap; anchors.fill: parent; onClicked: if (b.sure !== "" && !b.armed) b.armed = true; else { b.armed = false; b.clicked() } }
}
