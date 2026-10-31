import type { AppView } from "@/stores/uiStore";
import { AgentsView } from "./AgentsView";
import { AssetsView } from "./AssetsView";
import { AudioView } from "./AudioView";
import { CanvasView } from "./CanvasView";
import { GalleryView } from "./GalleryView";
import { LlmView } from "./LlmView";
import { ProjectsView } from "./ProjectsView";
import { SkillsView } from "./SkillsView";

export function SectionView({ view }: { view: AppView }) {
  switch (view) {
    case "agent":
      return <AgentsView />;
    case "llm":
      return <LlmView />;
    case "skills":
      return <SkillsView />;
    case "connectors":
      return <CanvasView />;
    case "audio":
      return <AudioView />;
    case "projects":
      return <ProjectsView />;
    case "assets":
      return <AssetsView />;
    case "gallery":
      return <GalleryView />;
    default:
      return null;
  }
}
