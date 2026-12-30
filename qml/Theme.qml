pragma Singleton
import QtQuick

// The palette of hyperV and of the phone shell: black, tonal greys, cyan
// and mint. Sizes in logical px (558 x 1240 upright).
QtObject {
    readonly property color bg:      "#000000"
    readonly property color card:    "#1a1d1c"
    readonly property color high:    "#242827"
    readonly property color highest: "#2e3331"
    readonly property color fg:      "#e4e8e6"
    readonly property color fgDim:   "#94a09b"
    readonly property color accent:  "#00ffff"
    readonly property color up:      "#00ffb7"
    readonly property color down:    "#ff6b6b"
    readonly property int edge: 16       // from the pills at the top and the bottom to the edge
    readonly property string font:   "CaskaydiaCove NF"
    readonly property string icons:  "Material Symbols Rounded"
    readonly property var coins: ({ BTC: "#f7931a", ETH: "#627eea", SOL: "#9945ff", BNB: "#c99400", XRP: "#4b5a66", DOGE: "#a68b22", HYPE: "#259c8d", ADA: "#0033ad", AVAX: "#e84142", LINK: "#2a5ada", SUI: "#3b86cf", TRX: "#d8060a" })
    function coin(b) {
        if (coins[b]) return coins[b]
        let h = 0
        for (let i = 0; i < b.length; i++) h += b.charCodeAt(i)
        return Qt.hsla((h * 47 % 360) / 360, 0.5, 0.42, 1)
    }
}
