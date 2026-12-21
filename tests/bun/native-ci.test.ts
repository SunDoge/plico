import { compiledTests } from "./compiled";
import { desktopCases, desktopFeatures, desktopMediaCases, desktopMediaFeatures, desktopPackageTests } from "./desktop-cases";
import { gpuCases, gpuMediaCases, gpuMediaFeatures } from "./gpu-cases";

desktopPackageTests();
compiledTests([...desktopCases, ...gpuCases], { features: desktopFeatures });
if (process.platform === "linux") {
  // Keep the headless Gallery media component free of the default desktop feature.
  compiledTests([...desktopMediaCases, ...gpuMediaCases], {
    features: [...desktopMediaFeatures, ...gpuMediaFeatures],
    noDefaultFeatures: true,
  });
}
