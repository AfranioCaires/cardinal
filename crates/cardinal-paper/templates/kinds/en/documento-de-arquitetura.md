---
title: Architecture document
description: Context, containers, decisions and risks of a system, with the project's diagrams.
aesthetic: especime
---

::toc

::pagebreak

# Introduction

Describe in a few lines **what the system does**, who it is for and why it exists. This document records the architecture decisions and should follow the system as long as it changes.

## Goals

1. The main business goal the architecture has to meet.
2. A quality goal, such as availability, performance or security.
3. An evolution goal, such as ease of maintenance.

## Stakeholders

| Role | Person or team | Expectation |
|---|---|---|
| Product | | What they need to know about the architecture |
| Development | | What they need to know about the architecture |
| Operations | | What they need to know about the architecture |

# Constraints

- Technical constraints: required languages, platforms and services.
- Organizational constraints: deadlines, budget and processes.
- Conventions: code, documentation and versioning standards.

# Context

The system and the people and external systems it talks to. Insert the project's context diagram below.

::diagram

# Containers

The applications, databases and queues that make up the system, with the technology of each and how they communicate.

::diagram

| Container | Technology | Responsibility |
|---|---|---|
| | | |

# Decisions

Record each important decision with its context, the chosen option and the consequences.

> *Decision 1.* Context, chosen option, discarded alternatives and consequences.

# Risks and technical debt

- A known risk, its likelihood, its impact and the planned mitigation.
- A technical debt and when it should be paid.

---

# Glossary

| Term | Definition |
|---|---|
| | |
