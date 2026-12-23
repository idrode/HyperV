// The logo of a coin; its first letter while it arrives, or if there is none.
import QtQuick
import HyperV

Rectangle {
    id: c
    property string base: ""
    width: 34; height: width; radius: width / 2
    color: logo.status === Image.Ready ? "transparent" : Theme.coin(base)
    T { visible: logo.status !== Image.Ready; anchors.centerIn: parent; text: c.base.charAt(0).toUpperCase(); font.pixelSize: c.width * 0.45; font.bold: true; color: "#ffffff" }
    Image { id: logo; anchors.fill: parent; asynchronous: true; mipmap: true; source: { Hub.logos; return c.base !== "" ? Hub.logo(c.base) : "" } }
}
