import { compiledTests } from "./compiled";
import { desktopCases, desktopMediaCases, desktopMediaFeatures, desktopPackageTests } from "./desktop-cases";

desktopPackageTests();
compiledTests(desktopCases);
if (process.platform === "linux") {
  compiledTests(desktopMediaCases, { features: desktopMediaFeatures, noDefaultFeatures: true });
}
