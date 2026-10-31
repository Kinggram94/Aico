import fs from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "../src/components");
const limit = 200;
// 存量超限文件的基线豁免：只允许既有文件在当前行数内存在，
// 新文件与豁免后再度增长的新增超限都会失败。修掉一个文件后请从这里删除对应条目。
const baseline = new Map(
  Object.entries({
    "src\\components\\chat\\AssistantMessage.tsx": 227,
    "src\\components\\chat\\AttachmentGrid.tsx": 240,
    "src\\components\\chat\\PromptCard.tsx": 314,
    "src\\components\\composer\\Composer.tsx": 369,
    "src\\components\\connectors\\ComfyMaintenanceSection.tsx": 296,
    "src\\components\\connectors\\ConnectorDialog.tsx": 207,
    "src\\components\\sections\\AssetsView.tsx": 1732,
    "src\\components\\sections\\GalleryView.tsx": 812,
    "src\\components\\sections\\llm\\LlmPresetDialog.tsx": 203,
    "src\\components\\sections\\ProjectsView.tsx": 475,
    "src\\components\\sections\\SkillsView.tsx": 772,
    "src\\components\\settings\\AgentMcpSection.tsx": 203,
    "src\\components\\settings\\AgentToolPickerDialog.tsx": 226,
    "src\\components\\settings\\ProviderDialog.tsx": 211,
    "src\\components\\settings\\RoleDialog.tsx": 205,
    "src\\components\\shell\\AppSidebar.tsx": 224,
    "src\\components\\shell\\SidebarProjectGroups.tsx": 325,
    "src\\components\\remote\\RemotePairDialog.tsx": 455,
    "src\\components\\settings\\ComfySettingsPanel.tsx": 265,
    "src\\components\\settings\\HomeWallpaperSetting.tsx": 208,
    "src\\components\\settings\\RemoteAccessPanel.tsx": 599,
    "src\\components\\storyboard\\BatchGenerateDialog.tsx": 737,
    "src\\components\\storyboard\\StoryboardDialog.tsx": 344,
    "src\\components\\storyboard\\StoryboardGenerateDialog.tsx": 231,
    "src\\components\\workflow\\WorkflowRunDialog.tsx": 1284,
  }).map(([file, lines]) => [normalize(file), lines]),
);
const offenders = [];

function normalize(relative) {
  return relative.replace(/\//g, "\\");
}

function walk(directory) {
  for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
    const target = path.join(directory, entry.name);
    if (entry.isDirectory()) walk(target);
    else if (entry.name.endsWith(".tsx")) {
      const content = fs.readFileSync(target, "utf8");
      const normalized = content.endsWith("\n") ? content.slice(0, -1) : content;
      const lines = normalized.split(/\r?\n/).length;
      if (lines <= limit) continue;
      const allowed = baseline.get(normalize(path.relative(process.cwd(), target)));
      if (allowed !== undefined && lines <= allowed) continue;
      offenders.push({ file: path.relative(process.cwd(), target), lines });
    }
  }
}

walk(root);
if (offenders.length) {
  for (const item of offenders) console.error(`${item.lines} lines  ${item.file}`);
  process.exitCode = 1;
} else {
  console.log(
    baseline.size
      ? `All components are within ${limit} lines (${baseline.size} baseline files grandfathered).`
      : `All components are within ${limit} lines.`,
  );
}
