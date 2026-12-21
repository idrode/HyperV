// A Material Symbols icon by its ligature name ("add").
import QtQuick

Text {
    property bool filled: false
    font.family: Theme.icons
    font.pixelSize: 24
    font.variableAxes: { "FILL": filled ? 1 : 0, "wght": 400, "opsz": 24 }
    renderType: Text.NativeRendering
    color: Theme.fg
    horizontalAlignment: Text.AlignHCenter
    verticalAlignment: Text.AlignVCenter
}
