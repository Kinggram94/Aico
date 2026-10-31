import { create } from "zustand";
import { api } from "@/lib/api";
import type { Project, ProjectDraft } from "@/types";

interface ProjectState {
  projects: Project[];
  loading: boolean;
  initialized: boolean;
  refresh: () => Promise<Project[]>;
  create: (draft: ProjectDraft) => Promise<Project>;
  update: (id: string, draft: ProjectDraft) => Promise<Project>;
  remove: (id: string) => Promise<void>;
}

export const useProjectStore = create<ProjectState>((set, get) => ({
  projects: [],
  loading: false,
  initialized: false,

  refresh: async () => {
    set({ loading: true });
    try {
      const projects = await api.listProjects();
      set({ projects, loading: false, initialized: true });
      return projects;
    } catch (error) {
      set({ loading: false, initialized: true });
      throw error;
    }
  },

  create: async (draft) => {
    const project = await api.createProject(draft);
    set((state) => ({ projects: [project, ...state.projects] }));
    void get().refresh().catch(() => {});
    return project;
  },

  update: async (id, draft) => {
    const project = await api.updateProject(id, draft);
    set((state) => ({
      projects: state.projects.map((item) => (item.id === id ? project : item)),
    }));
    return project;
  },

  remove: async (id) => {
    await api.deleteProject(id);
    set((state) => ({
      projects: state.projects.filter((item) => item.id !== id),
    }));
  },
}));
