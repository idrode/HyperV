// A row of options, one chosen. options: [[key, text]...]
import QtQuick
import HyperV

Rectangle {
    id: seg
    property var options: []
    property string value
    property int size: 13
    signal chosen(string key)
    height: 40; radius: 20; color: Theme.card
    implicitWidth: 300
    Row {
        anchors.fill: parent
        Repeater {
            model: seg.options
            Rectangle {
                id: o
                required property var modelData
                readonly property bool on: modelData[0] === seg.value
                width: seg.width / seg.options.length; height: seg.height; radius: height / 2
                color: on ? Theme.up : tap.pressed ? Theme.highest : "transparent"
                T { anchors.centerIn: parent; text: o.modelData[1]; font.pixelSize: seg.size; font.bold: o.on; color: o.on ? "#000000" : Theme.fgDim }
                MouseArea { id: tap; anchors.fill: parent; onClicked: seg.chosen(o.modelData[0]) }
            }
        }
    }
}
