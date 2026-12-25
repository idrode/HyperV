// The sheet from below with the indicators to show.
import QtQuick
import HyperV

Item {
    id: sheet
    property bool open: false
    property real k: open ? 1 : 0
    required property var win
    signal editScripts()
    Behavior on k { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
    visible: k > 0
    readonly property bool low: height < 640       // on its side

    Rectangle { anchors.fill: parent; color: "#000000"; opacity: 0.55 * sheet.k }
    MouseArea { anchors.fill: parent; onClicked: sheet.open = false }

    Rectangle {
        width: Math.min(parent.width, sheet.low ? 900 : 560); height: Math.min(col.implicitHeight + 96, parent.height - 10)
        anchors.horizontalCenter: parent.horizontalCenter
        y: parent.height - (height - 28) * sheet.k
        radius: 28
        color: Theme.card
        MouseArea { anchors.fill: parent }
        T { x: 22; y: 16; height: 44; text: "Indicadores"; font.pixelSize: 19; font.bold: true }
        Btn { anchors { right: parent.right; rightMargin: 16 } y: 16; main: true; icon: "add"; text: "Crear indicador"; onClicked: sheet.editScripts() }
        Flickable {
        anchors { fill: parent; topMargin: 68; leftMargin: 16; rightMargin: 16; bottomMargin: 28 }
        contentHeight: col.implicitHeight; clip: true; boundsBehavior: Flickable.StopAtBounds
        Grid {
            id: col
            columns: sheet.low ? 2 : 1
            width: parent.width
            spacing: 4
            readonly property real each: (width - (columns - 1) * spacing) / columns
            Rectangle {
                width: col.each; height: sheet.low ? 52 : 62; radius: 20
                color: tapMine.pressed ? Theme.high : "transparent"
                Column {
                    anchors { left: parent.left; leftMargin: 6; verticalCenter: parent.verticalCenter }
                    spacing: 2
                    T { text: "Mis indicadores"; font.pixelSize: 16; color: Theme.up }
                    T { text: sheet.win.scripts.length === 0 ? "Escribe los tuyos en Rhai" : sheet.win.scripts.length + " guardados · editar"; font.pixelSize: 12; color: Theme.fgDim }
                }
                Sym { anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter } text: "chevron_right"; color: Theme.up }
                MouseArea { id: tapMine; anchors.fill: parent; onClicked: sheet.editScripts() }
            }
            Seg { width: col.each; visible: sheet.win.shown.foot === true; value: sheet.win.footMode; options: [["bidask", "Venta × compra"], ["delta", "Delta"], ["volume", "Volumen"]]; onChosen: m => sheet.win.setFootMode(m) }
            Repeater {
                model: [["island", "Precio en la isla", "Este par, siempre a la vista arriba"], ["volume", "Volumen", "Barras bajo el precio"], ["rsi", "RSI Modificado", "%B reescalado, en su propio panel"], ["rsi14", "RSI (14)", "Índice de fuerza relativa, 30 y 70"],
                    ["bb", "Bandas de Bollinger", "Media de 20 y 2 desviaciones, sobre el precio"], ["adx", "ADX y DMI (14)", "Fuerza de la tendencia, +DI y −DI"], ["cvdd", "CVDD (on-chain)", "Solo BTC: suelo de los ciclos · datos de Bitview"], ["liq", "Liquidaciones (ΔOI)", "Mapa de calor estimado, velas de 5m a 4h"],
                    ["foot", "Footprint", "Compras y ventas a cada precio"], ["oi", "Open interest", "De tu servidor, solo Hyperliquid"], ["delta", "Delta agresivo", "Compras menos ventas en dólares, de tu servidor"]]
                delegate: Rectangle {
                    id: row
                    required property var modelData
                    readonly property bool on: modelData[0] === "island" ? sheet.win.island === sheet.win.symbol : sheet.win.shown[modelData[0]] === true
                    width: col.each; height: sheet.low ? 52 : 62; radius: 20
                    color: tap.pressed ? Theme.high : "transparent"
                    Column {
                        anchors { left: parent.left; leftMargin: 6; verticalCenter: parent.verticalCenter }
                        spacing: 2
                        T { text: row.modelData[1]; font.pixelSize: 16 }
                        T { text: row.modelData[2]; font.pixelSize: 12; color: Theme.fgDim }
                    }
                    Rectangle {
                        anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
                        width: 54; height: 32; radius: 16
                        color: row.on ? Theme.up : Theme.highest
                        Rectangle {
                            x: row.on ? 26 : 4; y: 4; width: 24; height: 24; radius: 12
                            color: row.on ? "#000000" : Theme.fgDim
                            Behavior on x { NumberAnimation { duration: 140 } }
                        }
                    }
                    MouseArea { id: tap; anchors.fill: parent; onClicked: if (row.modelData[0] === "island") sheet.win.pinIsland(); else sheet.win.toggleIndicator(row.modelData[0]) }
                }
            }
        }
        }
    }
}
