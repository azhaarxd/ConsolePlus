export type ExploreStory = {
  title: string;
  summary: string;
  body: string;
  image: string;
  background: string;
  action?: "controller" | "control-center";
};

export const exploreStories: ExploreStory[] = [
  {
    title: "Ready for a PS5 Adventure?",
    summary: "ASTRO's PLAYROOM is pre-loaded and waiting for you! Explore the new capabilities of PS5 and feel the world through your controller.",
    body: "Join Astro and the crew on a journey through four worlds inside the PS5. Each world introduces a different part of the DualSense wireless controller, from the pull of the adaptive triggers to the feel of tiny footsteps.",
    image: "/console/adventure.webp", background: "/console/adventure.webp", action: "controller",
  },
  {
    title: "Introducing... Explore",
    summary: "Discover stories and updates from the world of PlayStation.",
    body: "Move through the cards to browse stories. Select a story for a closer look. Press the circle button to return to where you left off.",
    image: "/console/discover.svg", background: "/console/discover.svg",
  },
  {
    title: "PlayStation 5® User Experience",
    summary: "Take a look around your new home screen.",
    body: "Press the PS button to open Control Center. Its cards give you access to activities, sound, accessories, and the game you are playing.",
    image: "/console/experience.svg", background: "/console/experience.svg", action: "control-center",
  },
  {
    title: "The PS Plus Collection",
    summary: "A collection of PlayStation 4 games that helped define a generation.",
    body: "The PlayStation Plus Collection was part of the original PS5 launch. Your own installed titles are available in Game Library at the end of the Games row.",
    image: "/console/collection.webp", background: "/console/collection.webp",
  },
  {
    title: "Create button",
    summary: "A closer look at the DualSense wireless controller.",
    body: "The Create button sits to the left of the touch pad. The PS button opens Control Center, where Accessories shows the controller connected to this launcher.",
    image: "/console/create.webp", background: "/console/create.webp",
  },
];

export const plusLineup: ExploreStory = {
  title: "November PlayStation Plus games",
  summary: "Bugsnax arrives on PS5.",
  body: "At the PS5 launch in November 2020, Bugsnax joined PlayStation Plus alongside the PS4 games Hollow Knight: Voidheart Edition and Middle-earth: Shadow of War.",
  image: "/console/plus-november.webp", background: "/console/plus-november.webp",
};

export const nowLineup: ExploreStory = {
  title: "November on PlayStation Now",
  summary: "F1 2020, Injustice 2 and RAGE 2",
  body: "These three games headlined the November 2020 PlayStation Now lineup as the service arrived on PS5. Open Game Library to play titles installed on this computer.",
  image: "/console/now-november.webp", background: "/console/now-november.webp",
};
