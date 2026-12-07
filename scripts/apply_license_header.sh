#!/usr/bin/env bash
# -------------------------------------------------------------------------------------------------
#  SPDX-License-Identifier: Apache-2.0
#  Copyright 2026 Bijective Labs
#  https://bijectivelabs.dev
#
#  Licensed under the Apache License, Version 2.0 (the "License");
#  you may not use this file except in compliance with the License.
#  You may obtain a copy of the License at http://www.apache.org/licenses/LICENSE-2.0
#
#  Unless required by applicable law or agreed to in writing, software
#  distributed under the License is distributed on an "AS IS" BASIS,
#  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
#  See the License for the specific language governing permissions and
#  limitations under the License.
# -------------------------------------------------------------------------------------------------
#
# Applies the 15-line Apache-2.0 SPDX header to all open-core source files.
# Run from repository root: bash scripts/apply_license_header.sh

set -euo pipefail

CORE="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

# Header for Rust files (prefix //)
cat > /tmp/rs_header.txt << 'EOF'
# -------------------------------------------------------------------------------------------------
#  SPDX-License-Identifier: Apache-2.0
#  Copyright 2026 Bijective Labs
#  https://bijectivelabs.dev
#
#  Licensed under the Apache License, Version 2.0 (the "License");
#  you may not use this file except in compliance with the License.
#  You may obtain a copy of the License at http://www.apache.org/licenses/LICENSE-2.0
#
#  Unless required by applicable law or agreed to in writing, software
#  distributed under the License is distributed on an "AS IS" BASIS,
#  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
#  See the License for the specific language governing permissions and
#  limitations under the License.
# -------------------------------------------------------------------------------------------------
EOF

# Header for Python files (prefix #)
cat > /tmp/py_header.txt << 'EOF'
# -------------------------------------------------------------------------------------------------
#  SPDX-License-Identifier: Apache-2.0
#  Copyright 2026 Bijective Labs
#  https://bijectivelabs.dev
#
#  Licensed under the Apache License, Version 2.0 (the "License");
#  you may not use this file except in compliance with the License.
#  You may obtain a copy of the License at http://www.apache.org/licenses/LICENSE-2.0
#
#  Unless required by applicable law or agreed to in writing, software
#  distributed under the License is distributed on an "AS IS" BASIS,
#  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
#  See the License for the specific language governing permissions and
#  limitations under the License.
# -------------------------------------------------------------------------------------------------
EOF

# Header for Shell files (prefix #)
cat > /tmp/sh_header.txt << 'EOF'
# -------------------------------------------------------------------------------------------------
#  SPDX-License-Identifier: Apache-2.0
#  Copyright 2026 Bijective Labs
#  https://bijectivelabs.dev
#
#  Licensed under the Apache License, Version 2.0 (the "License");
#  you may not use this file except in compliance with the License.
#  You may obtain a copy of the License at http://www.apache.org/licenses/LICENSE-2.0
#
#  Unless required by applicable law or agreed to in writing, software
#  distributed under the License is distributed on an "AS IS" BASIS,
#  WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
#  See the License for the specific language governing permissions and
#  limitations under the License.
# -------------------------------------------------------------------------------------------------
EOF

# Convert headers to Rust format (// prefix)
sed 's/^# /\/\/ /; s/^#$/\/\//' /tmp/rs_header.txt > /tmp/rs_header_rs.txt

apply_rs() {
    local file="$1"
    # Check if file has old 2-line header
    if head -2 "$file" | grep -q '^\/\/ SPDX-License-Identifier:' && head -2 "$file" | tail -1 | grep -q '^\/\/ Copyright [0-9]\{4\} Bijective Labs'; then
        # Skip first 2 lines, prepend new header
        (cat /tmp/rs_header_rs.txt; tail -n +3 "$file") > "$file.tmp" && mv "$file.tmp" "$file"
    fi
}

apply_py() {
    local file="$1"
    # Check if file has old 2-line header
    if head -2 "$file" | grep -q '^# SPDX-License-Identifier:' && head -2 "$file" | tail -1 | grep -q '^# Copyright [0-9]\{4\} Bijective Labs'; then
        # Skip first 2 lines, prepend new header
        (cat /tmp/py_header.txt; tail -n +3 "$file") > "$file.tmp" && mv "$file.tmp" "$file"
    fi
}

apply_sh() {
    local file="$1"
    # Check if file has shebang
    if head -1 "$file" | grep -q '^#!'; then
        # Has shebang: check if lines 2-3 are old header
        if head -3 "$file" | tail -2 | head -1 | grep -q '^# SPDX-License-Identifier:' && head -3 "$file" | tail -1 | grep -q '^# Copyright [0-9]\{4\} Bijective Labs'; then
            # Keep shebang, skip lines 2-3, prepend new header
            (head -1 "$file"; cat /tmp/sh_header.txt; tail -n +4 "$file") > "$file.tmp" && mv "$file.tmp" "$file"
        fi
    else
        # No shebang: check if lines 1-2 are old header
        if head -2 "$file" | grep -q '^# SPDX-License-Identifier:' && head -2 "$file" | tail -1 | grep -q '^# Copyright [0-9]\{4\} Bijective Labs'; then
            # Skip first 2 lines, prepend new header
            (cat /tmp/sh_header.txt; tail -n +3 "$file") > "$file.tmp" && mv "$file.tmp" "$file"
        fi
    fi
}

echo "Applying license header to Rust files..."
find "${CORE}" -name '*.rs' -not -path '*/target/*' -not -path '*/pro/**' -print0 |
    while IFS= read -r -d '' file; do
        apply_rs "$file"
    done

echo "Applying license header to Python files..."
find "${CORE}" -name '*.py' -not -path '*/target/*' -not -path '*/.venv/*' -not -path '*/__pycache__/*' -not -path '*/pro/**' -print0 |
    while IFS= read -r -d '' file; do
        apply_py "$file"
    done

echo "Applying license header to Shell files..."
find "${CORE}" -name '*.sh' -not -path '*/target/*' -not -path '*/pro/**' -print0 |
    while IFS= read -r -d '' file; do
        apply_sh "$file"
    done

echo "Done. Verifying..."
bash "${CORE}/scripts/ci/run_gates.sh" 2>&1 | grep -E '(Comment budget|Unit size|Source notices)'