import {
  BookOpen,
  Aperture,
  Clapperboard,
  PenLine,
  Plus,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import { useConfigStore } from "@/stores/configStore";
import { useUIStore } from "@/stores/uiStore";

const SUGGESTIONS = [
  {
    icon: BookOpen,
    title: "写一个短剧故事",
    prompt:
      "写一个都市题材短剧的第一集：一句话梗概、主角设定、分场大纲，主角要有明确的代价与成长。\n\n",
  },
  {
    icon: PenLine,
    title: "优化一条提示词",
    prompt:
      "把这条想法扩写成可直接粘贴到 ComfyUI 的提示词，并输出提示词卡：\n\n",
  },
  {
    icon: Aperture,
    title: "换一种画面风格",
    prompt:
      "把下面的画面描述改写成胶片摄影风格的英文提示词，主体、光线、构图保持具体：\n\n",
  },
  {
    icon: Clapperboard,
    title: "设计分镜镜头表",
    prompt:
      "把下面的场景拆成镜头表：景别、机位、运镜、光线、时长、转场，并给每个镜头配一条提示词。\n\n",
  },
];

export function EmptyState() {
  const providers = useConfigStore((state) => state.providers);
  const sendShortcut = useConfigStore(
    (state) => state.settings.chat.sendShortcut,
  );
  const openSettings = useUIStore((state) => state.openSettings);
  const setOnboardingOpen = useUIStore((state) => state.setOnboardingOpen);
  const setPendingDraft = useUIStore((state) => state.setPendingDraft);

  return (
    <div className="flex min-h-[58vh] flex-col items-center justify-center px-4 py-10">
      <div className="relative mb-6">
        <div className="absolute inset-0 rounded-full bg-accent/20 blur-2xl" />
        <div className="relative flex size-20 items-center justify-center rounded-2xl border border-border/70 bg-card shadow-soft">
          <img src="/aico-mark.png" alt="Aico" className="size-14" />
        </div>
      </div>
      <h1 className="text-[22px] font-semibold tracking-tight">
        今天想和 Aico 聊点什么？
      </h1>
      <p className="mt-2 max-w-md text-center text-sm leading-relaxed text-muted-foreground">
        本地保存、流式输出，支持 Markdown、公式与代码高亮。
        {providers.length === 0 ? "先添加一个模型就可以开始了。" : ""}
      </p>

      {providers.length === 0 ? (
        <div className="mt-6 flex gap-2">
          <Button variant="gradient" onClick={() => setOnboardingOpen(true)}>
            <Plus /> 添加 API 供应商
          </Button>
          <Button variant="outline" onClick={() => openSettings("models")}>
            打开设置
          </Button>
        </div>
      ) : (
        <div className="mt-8 grid w-full max-w-xl grid-cols-1 gap-2.5 sm:grid-cols-2">
          {SUGGESTIONS.map((item) => (
            <button
              key={item.title}
              type="button"
              onClick={() => setPendingDraft(item.prompt)}
              className="group flex items-start gap-3 rounded-xl border border-border/70 bg-card/55 p-3.5 text-left transition-all duration-200 hover:-translate-y-0.5 hover:border-accent/30 hover:bg-card hover:shadow-soft"
            >
              <span className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-accent/10 text-accent transition-colors group-hover:bg-accent/15">
                <item.icon className="size-4" />
              </span>
              <span>
                <span className="block text-[13px] font-medium text-foreground">
                  {item.title}
                </span>
                <span className="mt-0.5 block text-[11px] text-muted-foreground">
                  点击填入输入框
                </span>
              </span>
            </button>
          ))}
        </div>
      )}
      <p className="mt-8 text-[11px] text-muted-foreground/60">
        {sendShortcut === "enter"
          ? "Enter 发送 · Shift+Enter 换行"
          : "Ctrl+Enter 发送 · Shift+Enter 换行"}
      </p>
    </div>
  );
}
