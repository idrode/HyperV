// A rounded text field with an icon and a button to empty it.
import QtQuick
import HyperV

Rectangle {
    id: f
    property alias text: input.text
    property alias input: input
    property string hint
    property string icon: "search"
    signal done()
    implicitWidth: 200; height: 44; radius: 22; color: Theme.card
    border.width: 1; border.color: input.activeFocus ? Theme.up : "transparent"
    Sym { x: 13; height: parent.height; text: f.icon; font.pixelSize: 20; color: Theme.fgDim }
    TextInput {
        id: input
        anchors { fill: parent; leftMargin: 42; rightMargin: 40 }
        verticalAlignment: TextInput.AlignVCenter
        font.family: Theme.font; font.pixelSize: 15; color: Theme.fg; clip: true
        inputMethodHints: Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
        onAccepted: { focus = false; f.done() }
        T { anchors.fill: parent; text: f.hint; color: Theme.fgDim; visible: input.text === "" }
    }
    Sym {
        anchors.right: parent.right; width: 42; height: parent.height; text: "close"; font.pixelSize: 20; color: Theme.fgDim; visible: input.text !== ""
        MouseArea { anchors.fill: parent; onClicked: { input.text = ""; input.focus = false; f.done() } }
    }
}
