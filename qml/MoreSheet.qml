import QtQuick
import HyperV

Item {
    id: sheet
    required property var win
    required property var nav
    property real k: nav.more ? 1 : 0
    Behavior on k { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
    visible: k > 0
    Rectangle { x: sheet.nav.upright ? 0 : -sheet.nav.width; width: parent.width - x; height: parent.height + (sheet.nav.upright ? sheet.nav.height : 0); color: "#000000"; opacity: 0.55 * sheet.k }
    MouseArea { anchors.fill: parent; onClicked: sheet.nav.more = false }
    Rectangle {
        width: Math.min(parent.width - 2 * Theme.edge, 560); height: tiles.height + 32; radius: 28; opacity: sheet.k; color: Theme.card
        anchors.horizontalCenter: parent.horizontalCenter
        y: parent.height - height - 2 + 60 * (1 - sheet.k)
        MouseArea { anchors.fill: parent }
        Grid {
            id: tiles
            x: 14; y: 16; columns: 2; spacing: 8
            Repeater {
                model: [["liq", "Liquidaciones", "Mapa estimado y niveles", "local_fire_department"], ["flow", "Flujo", "Dinero que entra y sale", "swap_horiz"], ["whales", "Ballenas", "Las 100 cuentas más grandes", "water"], ["wallet", "Wallet", "Seguir cualquier cuenta", "account_balance_wallet"], ["funds", "Fondos", "Tu cuenta: órdenes y traspasos", "payments"], ["alerts", "Avisos", "Cuando un precio llegue", "notifications"]]
                Rectangle {
                    id: t
                    required property var modelData
                    width: (tiles.parent.width - 36) / 2; height: 76; radius: 20
                    color: tap.pressed ? Theme.highest : sheet.win.view === modelData[0] ? Theme.highest : Theme.high
                    Sym { id: ic; x: 14; height: parent.height; text: t.modelData[3]; color: Theme.up }
                    Column { anchors { left: ic.right; leftMargin: 12; right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                        T { text: t.modelData[1]; font.bold: true }
                        T { width: parent.width; text: t.modelData[2]; font.pixelSize: 11; color: Theme.fgDim; wrapMode: Text.Wrap } }
                    MouseArea { id: tap; anchors.fill: parent; onClicked: { sheet.nav.more = false; sheet.win.go(t.modelData[0]) } }
                }
            }
        }
    }
}
