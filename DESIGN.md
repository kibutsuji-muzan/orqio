# Orqio Design System

## Design Direction
- **Identity**: Precision Communication Automation OS — calm, high-clarity operational control panel with strict visual hierarchy and zero AI-slop gradients.
- **Typography**: `Geist` (UI & display) + `Geist Mono` (API keys, IDs, webhook URLs, template variables, tabular metrics).
- **Color System**:
  - Neutral Zinc base: `#fafafa` / `#ffffff` (light), `#09090b` / `#111113` (dark)
  - Primary Accent: Emerald (`#10b981` / `#059669`) for primary actions, active workspace indicators, and healthy connections
  - Semantic status: Success (`emerald-600`), Warning (`amber-500`), Error (`rose-600`), Info (`sky-600`)
- **Shape Scale**: Consistent `8px` (`rounded-lg`) for inputs/buttons, `12px` (`rounded-xl`) for cards/panels, `9999px` (`rounded-full`) for status pills.
- **Component Architecture**:
  - **KokonutUI** (`@kokonutui`): Command palette (`Cmd+K`), status islands, empty states, inline alerts, save-status indicators, drawers.
  - **Bklit UI** (`@bklit`): Area charts, line charts, bar charts, pie/donut charts, and funnel charts powered exclusively by live PostgreSQL aggregates.
  - **shadcn/ui**: Accessible dialogs, tables, forms, tabs, dropdowns, switches, and tooltips.
