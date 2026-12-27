#pragma once
#include "MainWindow.h"
#include "Session.h"
#include "app-bridge/src/lib.rs.h"
#include <KStatusNotifierItem>
#include <QMenu>
#include <cstdint>
#include <functional>

namespace kde {
class AppImageUpdate;

// The tray icon, the window and the shared timer behind them.
class App : public QObject {
    Q_OBJECT
public:
    explicit App(AppImageUpdate *updates = nullptr,
                 std::function<std::uint64_t()> clock = monotonicMilliseconds);
    void update();
    void showWindow();

private:
    static std::uint64_t monotonicMilliseconds();
    void setupMenu(AppImageUpdate *updates);
    static void addUpdates(QMenu &menu, AppImageUpdate &updates);
    void toggle();
    void refresh();
    std::function<std::uint64_t()> now;
    rust::Box<core::Timer> timer;
    Session session;
    MainWindow window;
    QTimer wake;
    KStatusNotifierItem tray;
    QAction *status = nullptr;
    QAction *action = nullptr;
};
} // namespace kde
