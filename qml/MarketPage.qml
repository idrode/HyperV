// Base of the Hyperliquid views: `d` is what Market (Rust) gives for `view`
// with `args`, asked again when there is news and only while it is seen.
import QtQuick
import HyperV

Item {
    id: page
    required property var win
    property string view
    property var args: ({})
    property var d: null
    readonly property bool wide: width > height
    function refresh() { if (visible) d = JSON.parse(Market.view(view, JSON.stringify(args))) }
    function tone(t) { return t > 0 ? (t === 2 ? "#ffd166" : Theme.up) : t < 0 ? Theme.down : Theme.fg }
    onArgsChanged: refresh()
    onVisibleChanged: refresh()
    Component.onCompleted: refresh()
    Connections { target: Market; enabled: page.visible; function onRevChanged() { page.refresh() } }
}
