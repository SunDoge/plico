import { archive, platform } from "anvix/package";

const gallery = cargoBinary({
  name: "gallery",
  package: "gallery",
  bin: "gallery",
  locked: true,
});

archive({
  name: "gallery-archive",
  format: "zip",
  files: {
    [platform.os === "windows" ? "gallery.exe" : "gallery"]: gallery,
    "LICENSE": "LICENSE",
  },
});
