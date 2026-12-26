#pragma once
#include <QLabel>
#include <QPushButton>
#include <QVBoxLayout>
#include <QWidget>

namespace kde {
// Shows what the core reports. Closing it leaves the app in the tray.
class MainWindow : public QWidget {
    Q_OBJECT
public:
    MainWindow();
    void setText(const QString &status, const QString &action);
    void open();

signals:
    void toggled();

private:
    QLabel label;
    QPushButton button;
    QVBoxLayout rows{this};
};
} // namespace kde
