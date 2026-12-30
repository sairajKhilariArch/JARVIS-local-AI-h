"""Keep the production brain independent of legacy and flat module imports."""

import ast
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
BRAIN = ROOT / "brain"
FLAT_LEGACY_PACKAGES = {
    "agents",
    "app",
    "computer_control",
    "config",
    "development",
    "language",
    "localcalendar",
    "mcp_host",
    "monitoring",
    "news",
    "speech",
    "tasks",
    "tools",
    "voice",
    "weather",
    "websearch",
}


class BrainArchitectureTests(unittest.TestCase):
    def test_production_brain_uses_canonical_imports(self):
        violations = []
        for path in BRAIN.rglob("*.py"):
            relative = path.relative_to(BRAIN)
            if "legacy" in relative.parts or "tests" in relative.parts:
                continue
            try:
                tree = ast.parse(path.read_text(encoding="utf-8-sig"), filename=str(path))
            except (OSError, SyntaxError) as error:
                violations.append(f"{relative}: cannot parse: {error}")
                continue

            for node in ast.walk(tree):
                if isinstance(node, ast.Import):
                    modules = [alias.name for alias in node.names]
                elif isinstance(node, ast.ImportFrom):
                    modules = [node.module or ""]
                else:
                    continue

                for module in modules:
                    if module == "brain.legacy" or module.startswith("brain.legacy."):
                        violations.append(f"{relative}:{node.lineno}: {module}")
                    elif module.split(".", 1)[0] in FLAT_LEGACY_PACKAGES and not module.startswith("brain."):
                        violations.append(f"{relative}:{node.lineno}: {module}")

        self.assertEqual(violations, [], "Production imports must use canonical brain packages")


if __name__ == "__main__":
    unittest.main()
