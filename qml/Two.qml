// Two lines of figures to the right: [text, tone] each
import QtQuick
import HyperV

Column {
    property var a: ["", 0]
    property var b: ["", 0]
    property int big: 15
    function tint(t, plain) { return t > 0 ? Theme.up : t < 0 ? Theme.down : plain }
    anchors.verticalCenter: parent ? parent.verticalCenter : undefined
    spacing: 2
    T { width: parent.width; horizontalAlignment: Text.AlignRight; text: parent.a[0]; font.pixelSize: parent.big; color: parent.tint(parent.a[1], Theme.fg) }
    T { width: parent.width; horizontalAlignment: Text.AlignRight; text: parent.b[0]; font.pixelSize: 12; color: parent.tint(parent.b[1], Theme.fgDim) }
}
