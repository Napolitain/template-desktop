#pragma once

namespace security {
// Call before starting workers. Installed restrictions cannot be undone.
void restrict_process() noexcept;
} // namespace security
