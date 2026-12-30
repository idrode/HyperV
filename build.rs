use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

fn main() {
    println!("cargo:rerun-if-changed=cpp/meshitem.h");
    println!("cargo:rerun-if-changed=cpp/roundicon.h");
    CxxQtBuilder::new_qml_module(QmlModule::new("HyperV").qml_files([
        QmlFile::from("qml/Main.qml"),
        QmlFile::from("qml/ChartPage.qml"),
        QmlFile::from("qml/CoinReel.qml"),
        QmlFile::from("qml/CoinPanel.qml"),
        QmlFile::from("qml/ListPage.qml"),
        QmlFile::from("qml/IndicatorSheet.qml"),
        QmlFile::from("qml/ScriptSheet.qml"),
        QmlFile::from("qml/Coin.qml"),
        QmlFile::from("qml/MarketPage.qml"),
        QmlFile::from("qml/Seg.qml"),
        QmlFile::from("qml/Field.qml"),
        QmlFile::from("qml/IconButton.qml"),
        QmlFile::from("qml/Two.qml"),
        QmlFile::from("qml/CoinPicker.qml"),
        QmlFile::from("qml/RankingPage.qml"),
        QmlFile::from("qml/MapPage.qml"),
        QmlFile::from("qml/LiqPage.qml"),
        QmlFile::from("qml/FlowPage.qml"),
        QmlFile::from("qml/WhalesPage.qml"),
        QmlFile::from("qml/WalletPage.qml"),
        QmlFile::from("qml/FundsPage.qml"),
        QmlFile::from("qml/AlertsPage.qml"),
        QmlFile::from("qml/Btn.qml"),
        QmlFile::from("qml/NavBar.qml"),
        QmlFile::from("qml/MoreSheet.qml"),
        QmlFile::from("qml/Sym.qml"),
        QmlFile::from("qml/T.qml"),
        QmlFile::from("qml/Theme.qml").singleton(true),
    ]))
    .qt_module("Quick")
    .include_dir("cpp")
    .files(["src/chart.rs", "src/hub.rs", "src/market.rs", "src/funds.rs", "src/icons.rs"])
    .build();
}
