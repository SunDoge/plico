import { compiledTests } from "./compiled";
import { desktopCases, desktopFeatures, desktopMediaCases, desktopMediaFeatures, desktopPackageTests } from "./desktop-cases";

desktopPackageTests();
compiledTests(desktopCases, { features: desktopFeatures });
if (process.platform === "linux") {
  compiledTests(desktopMediaCases, { features: desktopMediaFeatures, noDefaultFeatures: true });
}
