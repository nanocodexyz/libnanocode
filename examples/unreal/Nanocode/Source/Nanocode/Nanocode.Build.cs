using System;
using System.IO;
using UnrealBuildTool;

public class Nanocode : ModuleRules
{
	public Nanocode(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
		PublicDependencyModuleNames.AddRange(new string[] { "Core", "CoreUObject", "Engine" });

		string Root = Path.Combine(PluginDirectory, "ThirdParty", "libnanocode");
		if (Target.Platform == UnrealTargetPlatform.Win64)
		{
			string Library = Path.Combine(Root, "x86_64-pc-windows-msvc");
			PublicSystemIncludePaths.Add(Library);
			PublicAdditionalLibraries.Add(Path.Combine(Library, "nanocode.lib"));
			PublicSystemLibraries.AddRange(File.ReadAllText(Path.Combine(Library, "link.txt")).Split(new char[] { ' ', '\n', '\r' }, StringSplitOptions.RemoveEmptyEntries));
		}
		else if (Target.Platform == UnrealTargetPlatform.Mac)
		{
			string Library = Path.Combine(Root, "aarch64-apple-darwin");
			PublicSystemIncludePaths.Add(Library);
			PublicAdditionalLibraries.Add(Path.Combine(Library, "libnanocode.a"));
			PublicFrameworks.AddRange(new string[] { "Security", "CoreFoundation", "SystemConfiguration" });
			PublicSystemLibraries.Add("iconv");
		}
		else if (Target.Platform == UnrealTargetPlatform.Linux)
		{
			string Library = Path.Combine(Root, "x86_64-unknown-linux-gnu");
			PublicSystemIncludePaths.Add(Library);
			PublicAdditionalLibraries.Add(Path.Combine(Library, "libnanocode.a"));
		}
	}
}
