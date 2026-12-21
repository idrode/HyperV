import QtQuick

Rectangle {
    property string base: ""
    width: 34; height: width; radius: width / 2
    color: Theme.coin(base)
    T { anchors.centerIn: parent; text: parent.base.charAt(0).toUpperCase(); font.pixelSize: parent.width * 0.45; font.bold: true; color: "#ffffff" }
}
