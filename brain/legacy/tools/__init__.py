"""
Unified tool system for JARVIS.

A tool has a fixed name, a description, a checked input schema and one
function. The executor is the only way to run one. The model may ask for a
tool; it can never run code, a shell command or a new capability.

This is the foundation. Real tools are added in later steps.
"""

from brain.tools.audit import ToolAuditLog
from brain.tools.errors import (
    DuplicateTool,
    InvalidArguments,
    InvalidToolDefinition,
    PermissionDenied,
    ToolFailed,
    ToolSystemError,
    UnknownTool,
)
from brain.tools.executor import ToolExecutor, ToolResult
from brain.tools.permissions import PermissionPolicy
from brain.tools.pipeline import ToolPipeline
from brain.tools.registry import Tool, ToolRegistry
from brain.tools.schema import Parameter
from brain.tools.selection import ToolRequest, ToolSelector

__all__ = [
    "DuplicateTool",
    "InvalidArguments",
    "InvalidToolDefinition",
    "Parameter",
    "PermissionDenied",
    "PermissionPolicy",
    "Tool",
    "ToolAuditLog",
    "ToolExecutor",
    "ToolFailed",
    "ToolPipeline",
    "ToolRegistry",
    "ToolRequest",
    "ToolResult",
    "ToolSelector",
    "ToolSystemError",
    "UnknownTool",
]
