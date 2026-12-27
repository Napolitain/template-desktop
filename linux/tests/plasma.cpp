// Run through tests/plasma-session, so the lock service and the windows belong
// to a disposable compositor.
#include "plasma.h"
#include "App.h"
#include "AppImageUpdate.h"
#include "Instance.h"
#include <QApplication>
#include <QDBusConnection>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QFileInfo>
#include <QProcess>
#include <QTemporaryDir>
#include <QTest>
#include <iostream>
#include <stdexcept>

static void require(bool okay, const char *reason) {
    if (!okay) {
        throw std::runtime_error(reason);
    }
}

static QAction *action(const QString &text) {
    for (auto *widget : QApplication::topLevelWidgets()) {
        if (auto *menu = qobject_cast<QMenu *>(widget)) {
            for (auto *item : menu->actions()) {
                if (item->text() == text) {
                    return item;
                }
            }
        }
    }
    return nullptr;
}

static kde::MainWindow *window() {
    for (auto *widget : QApplication::topLevelWidgets()) {
        if (auto *found = qobject_cast<kde::MainWindow *>(widget)) {
            return found;
        }
    }
    throw std::runtime_error("the app has no window");
}

// The menu and the window must always agree.
static bool shows(const QString &status) {
    return action(status) != nullptr &&
           window()->findChild<QLabel *>()->text() == status;
}

static void until(auto predicate, const char *reason) {
    require(QTest::qWaitFor(predicate, 5000), reason);
}

static void exercise() {
    require(qEnvironmentVariableIsSet("APP_TEST_SESSION"),
            "start with tests/plasma-session");
    require(QGuiApplication::platformName() == "wayland", "Wayland session");
    auto bus = QDBusConnection::sessionBus();
    auto system = QDBusConnection::systemBus();
    ScreenSaver saver;
    LoginManager login;
    require(system.baseService() != bus.baseService() &&
                system.registerService("org.freedesktop.login1") &&
                system.registerObject("/org/freedesktop/login1", &login,
                                      QDBusConnection::ExportAllSignals),
            "private login service");
    require(bus.registerService("org.freedesktop.ScreenSaver") &&
                bus.registerObject("/ScreenSaver", &saver,
                                   QDBusConnection::ExportAllSlots |
                                       QDBusConnection::ExportAllSignals),
            "private lock service");

    QCoreApplication::setApplicationName("Template");
    QElapsedTimer elapsed;
    elapsed.start();
    std::uint64_t offset = 0;
    kde::App app(nullptr, [&] {
        return static_cast<std::uint64_t>(elapsed.elapsed()) + offset;
    });
    auto advance = [&](std::uint64_t minutes) {
        offset += minutes * 60000;
        app.update();
    };
    require(shows("Ready") && !window()->isVisible(), "quiet until opened");
    require(action("Automatic updates") == nullptr &&
                action("Check for Updates…") == nullptr,
            "no updater controls outside a release image");
    action("Open Template")->trigger();
    until([] { return window()->windowHandle()->isExposed(); },
          "Open shows the window");

    auto *button = window()->findChild<QPushButton *>();
    require(button->text() == "Start", "the button offers Start");
    QTest::mouseClick(button, Qt::LeftButton);
    require(shows("Waiting for your return · 0 min"),
            "a locked session holds the timer");
    saver.unlock();
    until([] { return shows("Running · 0 min"); }, "unlocking resumes");
    require(button->text() == "Pause" && action("Pause") != nullptr,
            "both controls offer Pause");
    advance(5);
    require(shows("Running · 5 min"), "time passes");
    emit login.PrepareForSleep(true);
    until([] { return shows("Waiting for your return · 5 min"); },
          "sleep holds the timer");
    advance(60);
    emit login.PrepareForSleep(false);
    until([] { return shows("Running · 5 min"); }, "waking resumes");

    // The text must also change by itself, on a real timer.
    offset += 59000;
    app.update();
    until([] { return shows("Running · 6 min"); }, "a timed change");

    window()->close();
    require(!window()->isVisible(), "closing hides the window");
    action("Pause")->trigger();
    require(shows("Paused · 6 min"), "Pause from the menu");
    action("Reset")->trigger();
    require(shows("Ready"), "Reset");

    // Something else already owns the name that the active app needs.
    require(bus.registerService(kde::busName), "private app name");
    QProcess second;
    second.start(APP_TEST_PROGRAM, {});
    require(second.waitForFinished(5000) &&
                second.exitStatus() == QProcess::NormalExit &&
                second.exitCode() == 1,
            "a stranger owning the app's name is reported");
    qInfo("PASS: window, tray menu, lock, sleep and a timed change");
}

// Publish the test program as a mounted AppImage only in this private session.
static void exerciseUpdateMenu() {
    QTemporaryDir root;
    require(root.isValid(), "private update directory");
    const auto image = root.filePath("Template.AppImage");
    const auto config =
        root.filePath("io.github.napolitain.template/settings.conf");
    require(QDir().mkpath(root.filePath("usr/bin")) &&
                QFile::link(QCoreApplication::applicationFilePath(),
                            root.filePath("usr/bin/template-kde")) &&
                QFile(image).open(QIODevice::NewOnly | QIODevice::WriteOnly),
            "private image paths");
    qputenv("XDG_CONFIG_HOME", QFile::encodeName(root.path()));
    qputenv("APPDIR", QFile::encodeName(root.path()));
    qputenv("APPIMAGE", QFile::encodeName(image));
    QCoreApplication::setApplicationVersion("2025.01.01");

    kde::AppImageUpdate updates;
    kde::App app(&updates);
    auto *toggle = action("Automatic updates");
    auto *manual = action("Check for Updates…");
    require(toggle != nullptr && toggle->isChecked() && manual != nullptr,
            "automatic checks on by default");
    toggle->trigger();
    require(!toggle->isChecked() && !updates.automatic() && manual->isEnabled(),
            "opting out keeps manual checks");
    const auto managed = root.filePath("managed");
    require(QFile::rename(config, managed) && QFile::link(managed, config),
            "link a managed config");
    toggle->trigger();
    auto *error = action("Could not save setting");
    require(!toggle->isChecked() && !updates.automatic() && error != nullptr &&
                error->isVisible() && QFile::symLinkTarget(config) == managed,
            "reject a write to managed settings and restore the checkmark");
    require(QFile::remove(config) && QFile::rename(managed, config),
            "restore writable preferences");
    toggle->trigger();
    require(toggle->isChecked() && updates.automatic() && !error->isVisible(),
            "a successful change clears the error");
    qInfo("PASS: update preferences, manual check and managed settings");
}

int main(int argc, char **argv) {
    const QApplication app(argc, argv);
    QApplication::setQuitOnLastWindowClosed(false);
    try {
        exercise();
        exerciseUpdateMenu();
        return 0;
    } catch (const std::exception &error) {
        std::cerr << "FAIL: " << error.what() << '\n';
        return 1;
    }
}
