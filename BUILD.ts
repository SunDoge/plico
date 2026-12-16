import { binary as cargoBinary } from "anvix/cargo";
import { archive } from "anvix/package";
import { target as platform } from "anvix/platform";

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
