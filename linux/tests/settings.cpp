#include "Settings.h"
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <unistd.h>

namespace fs = std::filesystem;
constexpr auto key = "AutomaticUpdates";

static void check(bool result, const char *reason) {
    if (!result) {
        std::cerr << reason << '\n';
        std::exit(1);
    }
}

static void roundTrip(const fs::path &root) {
    const auto config = root / "xdg";
    check(::setenv("XDG_CONFIG_HOME", config.c_str(), 1) == 0,
          "private XDG home");
    const auto file = config / "io.github.napolitain.template/settings.conf";
    const app::SettingsStore release(false);
    const app::SettingsStore dev(true);
    check(!release.readBool(key).has_value() && !fs::exists(config),
          "reading a missing preference creates nothing");
    check(release.writeBool(key, false) && !dev.readBool(key).has_value() &&
              dev.writeBool(key, true),
          "separate release and development stores");
    check(app::SettingsStore(false).readBool(key) == false &&
              app::SettingsStore(true).readBool(key) == true &&
              fs::exists(config /
                         "io.github.napolitain.template.dev/settings.conf"),
          "choices survive a fresh store");
    check(fs::status(file).permissions() ==
              (fs::perms::owner_read | fs::perms::owner_write),
          "new files are private");
    std::ofstream(file)
        << "# local\n[General]\nOther=42\n\n[Extra]\nAutomaticUpdates=true\n";
    check(!release.readBool(key).has_value() && release.writeBool(key, false),
          "ignore a matching name outside General");
    check(release.readBool(key) == false && release.writeBool(key, true),
          "edit only the selected key");
    std::ifstream saved(file);
    const std::string contents{std::istreambuf_iterator<char>(saved), {}};
    check(contents == "# "
                      "local\n[General]\nAutomaticUpdates=true\nOther=42\n\n["
                      "Extra]\nAutomaticUpdates=true\n",
          "preserve comments, other preferences and sections");
    std::ofstream(file) << " [General] \r\n AutomaticUpdates = 1 \r\n";
    check(release.readBool(key) == true, "whitespace and numeric boolean");
    std::ofstream(file)
        << "[General]\nAutomaticUpdates=true\nAutomaticUpdates=invalid\n";
    check(release.readBool(key) == false,
          "an invalid last value cannot enable checks");
}

static void managed(const fs::path &root) {
    const app::SettingsStore store(false);
    const auto file = root / "xdg/io.github.napolitain.template/settings.conf";
    fs::permissions(file, fs::perms::owner_read);
    check(!store.writeBool(key, true) && store.readBool(key) == false,
          "leave read-only files intact");
    fs::rename(file, root / "managed");
    fs::create_symlink(root / "managed", file);
    check(!store.writeBool(key, true) && fs::is_symlink(file) &&
              store.readBool(key) == false,
          "read managed links without replacing them");
    fs::remove(root / "managed");
    check(store.readBool(key) == false && !store.writeBool(key, true) &&
              fs::is_symlink(file),
          "do not replace a dangling link");
    fs::remove(file);
    fs::create_directory(file);
    check(!store.writeBool(key, true) && store.readBool(key) == false,
          "reject a non-file");
}

int main() {
    const auto root = fs::temp_directory_path() /
                      ("app-settings-" + std::to_string(::getpid()));
    check(fs::create_directory(root), "private directory");
    roundTrip(root);
    managed(root);
    check(::setenv("HOME", root.c_str(), 1) == 0 &&
              ::setenv("XDG_CONFIG_HOME", "relative", 1) == 0,
          "private home");
    check(app::SettingsStore(false).writeBool(key, false) &&
              fs::exists(root /
                         ".config/io.github.napolitain.template/settings.conf"),
          "relative XDG_CONFIG_HOME falls back to HOME");
    check(::unsetenv("HOME") == 0 &&
              !app::SettingsStore(false).writeBool(key, true),
          "no implicit write to the working directory");
    fs::remove_all(root);
}
