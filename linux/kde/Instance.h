#pragma once

#include <QDBusConnection>
#include <QDBusContext>
#include <QDBusServiceWatcher>
#include <QObject>
#include <cstdint>

namespace kde {
inline constexpr auto busName = "io.github.napolitain.template";

// One role name per flavor, and one shared name for the active app.
// A displaced release stays on the bus as a guardian while Dev owns the tray.
class Instance : public QObject, protected QDBusContext {
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "io.github.napolitain.template.Instance")

public:
    enum class Start : std::uint8_t { Active, Duplicate, Failed };
    explicit Instance(bool development);
    ~Instance() override;
    Start start();
    Q_SCRIPTABLE Q_SLOT bool park();
    Q_SCRIPTABLE Q_SLOT void quit();
    Q_SCRIPTABLE Q_SLOT void show();

signals:
    void activate();
    void deactivate();
    void showRequested();

private:
    Q_DISABLE_COPY_MOVE(Instance)
    Start startLocked();
    bool claimDesktop();
    void releaseDesktop();
    void resume();

    bool dev;
    bool active = false;
    bool parked = false;
    bool ownsRole = false;
    bool showOnResume = false;
    QDBusConnection bus;
    QDBusServiceWatcher watch;
};
} // namespace kde
