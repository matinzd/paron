import { defineCollection } from "astro:content";
import { glob } from "astro/loaders";
import { fileOf, pages } from "./pages.js";

const docs = defineCollection({
  loader: glob({
    base: "../docs",
    pattern: pages.map(fileOf),
    generateId: ({ entry }) => pages.find((page) => fileOf(page) === entry)!,
  }),
});

export const collections = { docs };
