#include "App.h"
#include "AppImageUpdate.h"
#include <QApplication>
#include <chrono>

namespace kde {
namespace {
QString text(const rust::String &value) {
    return QString::fromUtf8(value.data(),
                             static_cast<qsizetype>(value.size()));
}
} // namespace

App::App(AppImageUpdate *updates, std::function<std::uint64_t()> clock)
    : now(std::move(clock)), timer(core::new_timer()) {
    wake.setSingleShot(true);
    wake.setTimerType(Qt::PreciseTimer);
    connect(&wake, &QTimer::timeout, this, &App::update);
    connect(&session, &Session::changed, this, &App::update);
    connect(&window, &MainWindow::toggled, this, &App::toggle);
    setupMenu(updates);
    update();
}

void App::setupMenu(AppImageUpdate *updates) {
    const auto name = QCoreApplication::applicationName();
    tray.setStandardActionsEnabled(false);
    tray.setTitle(name);
    tray.setIconByPixmap(QIcon(":/app/app.svg"));
    tray.setStatus(KStatusNotifierItem::Active);
    connect(&tray, &KStatusNotifierItem::activateRequested, this,
            &App::showWindow);
    auto &menu = *tray.contextMenu();
    status = menu.addAction(QString());
    status->setEnabled(false);
    menu.addSeparator();
    menu.addAction("Open " + name, this, &App::showWindow);
    action = menu.addAction(QString(), this, &App::toggle);
    menu.addAction("Reset", this, [this] {
        timer->reset();
        update();
    });
    menu.addSeparator();
    if (updates != nullptr && updates->enabled()) {
        addUpdates(menu, *updates);
    }
    menu.addAction("Quit " + name, qApp, &QCoreApplication::quit);
    connect(&menu, &QMenu::aboutToShow, this, &App::refresh);
}

void App::addUpdates(QMenu &menu, AppImageUpdate &updates) {
    auto *automatic = menu.addAction(text(core::automatic_updates_label()));
    automatic->setCheckable(true);
    automatic->setChecked(updates.automatic());
    auto *error = menu.addAction(text(core::save_failed_label()));
    error->setEnabled(false);
    error->setVisible(false);
    connect(automatic, &QAction::triggered, &updates,
            [&updates, automatic, error](bool enabled) {
                error->setVisible(!updates.setAutomatic(enabled));
                automatic->setChecked(updates.automatic());
            });
    auto *item = menu.addAction(updates.menuText(), &updates, [&updates] {
        if (updates.ready()) {
            updates.restartIfReady();
        } else {
            updates.check();
        }
    });
    auto refreshItem = [&updates, item] {
        item->setText(updates.menuText());
        item->setEnabled(!updates.checking());
    };
    connect(&updates, &AppImageUpdate::changed, item, refreshItem);
    refreshItem();
}

std::uint64_t App::monotonicMilliseconds() {
    using namespace std::chrono;
    // Linux stops this clock during sleep, and nothing can set it back.
    return static_cast<std::uint64_t>(
        duration_cast<milliseconds>(steady_clock::now().time_since_epoch())
            .count());
}

void App::showWindow() { window.open(); }

void App::toggle() {
    timer->toggle(now());
    update();
}

// Tell the core what is happening now, then wake again when its text changes.
void App::update() {
    timer->set_present(now(), session.present());
    wake.stop();
    if (const auto delay = timer->next_change(now()); delay != 0) {
        wake.start(std::chrono::milliseconds(delay));
    }
    refresh();
}

void App::refresh() {
    const auto line = text(timer->status(now()));
    const auto verb = text(timer->action());
    status->setText(line);
    action->setText(verb);
    window.setText(line, verb);
}
} // namespace kde
