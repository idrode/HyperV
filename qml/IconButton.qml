import QtQuick
import HyperV

Rectangle {
    property alias icon: s.text
    property alias filled: s.filled
    property bool on: false
    signal clicked()
    width: 44; height: 44; radius: 22
    color: tap.pressed ? Theme.highest : on ? Theme.up : Theme.card
    Sym { id: s; anchors.centerIn: parent; font.pixelSize: 21; color: parent.on ? "#000000" : Theme.fg }
    MouseArea { id: tap; anchors.fill: parent; onClicked: parent.clicked() }
}
