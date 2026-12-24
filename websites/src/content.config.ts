import { defineCollection } from "astro:content";
import { glob } from "astro/loaders";
import { z } from "astro/zod";

export const groups = ["Start", "Guides", "Reference"] as const;

const docs = defineCollection({
  loader: glob({ pattern: "*.md", base: "./src/content/docs" }),
  schema: z.object({
    title: z.string(),
    description: z.string(),
    // The place in the menu.
    order: z.number(),
    group: z.enum(groups),
    // Shows the list of sections at the top of the page.
    contents: z.boolean().default(false),
  }),
});

export const collections = { docs };
