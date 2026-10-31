import {
  AudioLines,
  Bot,
  ChevronLeft,
  ChevronRight,
  Cpu,
  FolderPlus,
  Frame,
  Image,
  Images,
  PanelLeftClose,
  Search,
  Settings,
  Sparkles,
  SquarePen,
} from "lucide-react";
import { notify } from "@/lib/toast";
import { cn } from "@/lib/utils";
import { useChatStore } from "@/stores/chatStore";
import { useUIStore, type AppView } from "@/stores/uiStore";
import { SidebarConversationList } from "./SidebarConversationList";

interface NavItemProps {
  icon: typeof Search;
  label: string;
  active?: boolean;
  onClick: () => void;
}

function NavItem({ icon: Icon, label, active, onClick }: NavItemProps) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        "relative flex h-10 w-full items-center gap-2 rounded-md px-2.5 text-left text-[13px] transition-colors duration-[180ms]",
        active
          ? "font-medium text-foreground before:absolute before:left-0 before:top-1/2 before:h-4 before:w-[3px] before:-translate-y-1/2 before:rounded-full before:bg-foreground/80"
          : "text-muted-foreground hover:bg-rowhover hover:text-foreground",
      )}
    >
      <Icon
        className={cn(
          "size-[18px] shrink-0",
          active ? "text-foreground" : "text-muted-foreground",
        )}
        strokeWidth={1.6}
      />
      {label}
    </button>
  );
}

export function AppSidebar() {
  const conversations = useChatStore((state) => state.conversations);
  const currentId = useChatStore((state) => state.currentId);
  const view = useUIStore((state) => state.view);
  const setView = useUIStore((state) => state.setView);
  const setSearchOpen = useUIStore((state) => state.setSearchOpen);
  const toggleSidebar = useUIStore((state) => state.toggleSidebar);
  const openSettings = useUIStore((state) => state.openSettings);

  const navigate = (next: AppView) => {
    setView(next);
  };

  const create = async () => {
    try {
      await useChatStore.getState().openNewConversation();
      setView("chat");
    } catch (error) {
      notify.error("新建对话失败", error);
    }
  };

  const select = (id: string) => {
    void useChatStore.getState().selectConversation(id);
    setView("chat");
  };

  const currentIndex = conversations.findIndex((item) => item.id === currentId);
  const canGoBack = view === "chat" && currentIndex >= 0 && currentIndex < conversations.length - 1;
  const canGoForward = view === "chat" && currentIndex > 0;
  const go = (step: number) => {
    const target = conversations[currentIndex + step];
    if (target) select(target.id);
  };

  return (
    <aside className="flex w-[228px] shrink-0 flex-col border-r border-border bg-sidebar/85 backdrop-blur-2xl">
      <div
        data-tauri-drag-region
        className="flex h-11 shrink-0 items-center gap-1 px-3.5"
      >
        <button
          type="button"
          onClick={toggleSidebar}
          className="no-drag flex size-6 items-center justify-center rounded-md text-muted-foreground transition-colors duration-[180ms] hover:bg-rowhover hover:text-foreground"
          title="收起侧栏"
        >
          <PanelLeftClose className="size-4" strokeWidth={1.6} />
        </button>
        <button
          type="button"
          onClick={() => go(1)}
          disabled={!canGoBack}
          className="no-drag flex size-6 items-center justify-center rounded-md text-muted-foreground transition-colors duration-[180ms] hover:bg-rowhover hover:text-foreground disabled:opacity-30"
          title="上一个对话"
        >
          <ChevronLeft className="size-4" strokeWidth={1.6} />
        </button>
        <button
          type="button"
          onClick={() => go(-1)}
          disabled={!canGoForward}
          className="no-drag flex size-6 items-center justify-center rounded-md text-muted-foreground transition-colors duration-[180ms] hover:bg-rowhover hover:text-foreground disabled:opacity-30"
          title="下一个对话"
        >
          <ChevronRight className="size-4" strokeWidth={1.6} />
        </button>
      </div>

      <nav className="flex flex-col gap-px px-1.5 pt-1">
        <NavItem icon={SquarePen} label="新对话" onClick={() => void create()} />
        <NavItem icon={Search} label="搜索" onClick={() => setSearchOpen(true)} />
        <NavItem
          icon={Bot}
          label="Agent"
          active={view === "agent"}
          onClick={() => navigate("agent")}
        />
        <NavItem
          icon={Sparkles}
          label="技能"
          active={view === "skills"}
          onClick={() => navigate("skills")}
        />
        <NavItem
          icon={Cpu}
          label="模型"
          active={view === "llm"}
          onClick={() => navigate("llm")}
        />
        <NavItem
          icon={Frame}
          label="画布"
          active={view === "connectors"}
          onClick={() => navigate("connectors")}
        />
        <NavItem
          icon={AudioLines}
          label="音坊"
          active={view === "audio"}
          onClick={() => navigate("audio")}
        />
      </nav>

      <div className="mt-4 px-3.5 text-[11px] text-muted-foreground">工作区</div>
      <nav className="mt-1 flex flex-col gap-px px-1.5">
        <NavItem
          icon={FolderPlus}
          label="项目"
          active={view === "projects"}
          onClick={() => navigate("projects")}
        />
        <NavItem
          icon={Image}
          label="资产"
          active={view === "assets"}
          onClick={() => navigate("assets")}
        />
        <NavItem
          icon={Images}
          label="图库"
          active={view === "gallery"}
          onClick={() => navigate("gallery")}
        />
      </nav>

      <SidebarConversationList
        conversations={conversations}
        currentId={currentId}
        view={view}
        onSelect={select}
      />

      <div className="p-1.5">
        <button
          type="button"
          onClick={() => openSettings("general")}
          className="flex h-10 w-full items-center gap-2 rounded-md px-2.5 text-left text-[13px] text-muted-foreground transition-colors duration-[180ms] hover:bg-rowhover hover:text-foreground"
        >
          <Settings className="size-[18px] text-muted-foreground" strokeWidth={1.6} />
          设置
        </button>
      </div>
    </aside>
  );
}
