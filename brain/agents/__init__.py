"""Agents that live in their own modules and can be registered."""

from brain.legacy.agents.base import Agent
from brain.legacy.agents.code_reviewer_agent import (
    CodeReviewAgent,
    CodeReviewerAgent,
    ReviewAgent,
    ReviewerAgent,
)
from brain.legacy.agents.delegation_agent import (
    DelegationAgent,
    ParallelAgent,
    SubagentAgent,
    TaskDelegationAgent,
)
from brain.legacy.agents.code_runner_agent import (
    CodeExecutionAgent,
    CodeRunnerAgent,
    ExecuteCodeAgent,
    PythonRunnerAgent,
)
from brain.legacy.agents.document_agent import (
    AnalysisAgent,
    DocumentAgent,
    DocumentAnalyzer,
    DocumentAnalyzerAgent,
    DocumentReader,
    DocumentReaderAgent,
    FileAnalysisAgent,
    FileAnalyzer,
    FileAnalyzerAgent,
    FileAnalyserAgent,
    FileReader,
    FileReaderAgent,
    PdfAgent,
    PdfReader,
    ReaderAgent,
)
from brain.legacy.agents.file_agent import FileAgent
from brain.legacy.agents.memory_agent import (
    HermesMemoryAgent,
    MemoryAgent,
    PersistentMemoryAgent,
)
from brain.legacy.agents.scheduler_agent import (
    CronAgent,
    CronJobAgent,
    ReminderAgent,
    SchedulerAgent,
    TaskSchedulerAgent,
)
from brain.legacy.agents.session_search_agent import (
    ConversationSearchAgent,
    HistorySearchAgent,
    PastChatAgent,
    SessionSearchAgent,
)
from brain.legacy.agents.tts_text_agent import (
    SpeechTextAgent,
    TtsAgent,
    TtsTextAgent,
    VoiceTextAgent,
)
from brain.legacy.agents.librarian_agent import (
    GitHubAgent,
    LibrarianAgent,
    RepoAgent,
    RepoResearcherAgent,
)
from brain.legacy.agents.location_agent import LocationAgent
from brain.legacy.agents.app_discovery_agent import (
    AppDiscoveryAgent,
    ApplicationDiscoveryAgent,
)
from brain.legacy.agents.registry import AGENT_CLASSES, build_agents, get_agent

__all__ = [
    "Agent",
    "AnalysisAgent",
    "CodeExecutionAgent",
    "CodeReviewAgent",
    "CodeReviewerAgent",
    "DelegationAgent",
    "ParallelAgent",
    "SubagentAgent",
    "TaskDelegationAgent",
    "CodeRunnerAgent",
    "ExecuteCodeAgent",
    "PythonRunnerAgent",
    "DocumentAgent",
    "DocumentAnalyzer",
    "DocumentAnalyzerAgent",
    "DocumentReader",
    "DocumentReaderAgent",
    "FileAnalysisAgent",
    "FileAnalyzer",
    "FileAnalyzerAgent",
    "FileAnalyserAgent",
    "FileAgent",
    "FileReader",
    "FileReaderAgent",
    "GitHubAgent",
    "HermesMemoryAgent",
    "LibrarianAgent",
    "LocationAgent",
    "MemoryAgent",
    "PersistentMemoryAgent",
    "PdfAgent",
    "PdfReader",
    "ReaderAgent",
    "ReviewAgent",
    "ReviewerAgent",
    "SpeechTextAgent",
    "TtsAgent",
    "TtsTextAgent",
    "VoiceTextAgent",
    "RepoAgent",
    "RepoResearcherAgent",
    "ReminderAgent",
    "SchedulerAgent",
    "CronAgent",
    "CronJobAgent",
    "TaskSchedulerAgent",
    "AppDiscoveryAgent",
    "ApplicationDiscoveryAgent",
    "SessionSearchAgent",
    "ConversationSearchAgent",
    "HistorySearchAgent",
    "PastChatAgent",
    "AGENT_CLASSES",
    "build_agents",
    "get_agent",
]