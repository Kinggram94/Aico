import { Check, Sparkles } from "lucide-react";

export function OnboardingBrand() {
  return (
    <div className="relative hidden flex-col justify-between overflow-hidden bg-[#0b0b10] p-7 md:flex">
      <div className="absolute -left-20 -top-20 size-64 rounded-full bg-white/10 blur-3xl" />
      <div className="absolute -bottom-24 -right-16 size-64 rounded-full bg-white/5 blur-3xl" />
      <div className="relative">
        <img src="/aico-mark.png" alt="" className="size-12" />
        <h2 className="mt-6 text-[22px] font-semibold tracking-tight text-white">
          Aico
        </h2>
        <p className="mt-2 text-[12px] leading-relaxed text-white/45">
          本地优先的 AI 创作工作台。
        </p>
      </div>
      <ul className="relative space-y-3 text-[11.5px] text-white/55">
        {[
          "Agent 与 Skill 写剧本和提示词",
          "风格库 / 分镜库 / 剧本库开箱即用",
          "需要时 ComfyUI 兜底直接生成",
          "数据只保存在本机",
        ].map((item) => (
          <li key={item} className="flex items-center gap-2">
            <span className="flex size-4 items-center justify-center rounded-full bg-white/10">
              <Check className="size-2.5 text-white/70" />
            </span>
            {item}
          </li>
        ))}
      </ul>
      <div className="relative flex items-center gap-1.5 text-[10px] text-white/30">
        <Sparkles className="size-3" /> Built with Tauri 2 @Kinggram
      </div>
    </div>
  );
}
