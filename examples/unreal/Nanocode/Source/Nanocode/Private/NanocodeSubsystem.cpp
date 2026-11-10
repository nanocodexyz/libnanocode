#include "NanocodeSubsystem.h"

#include "HAL/FileManager.h"
#include "Misc/Paths.h"
#include "nanocode.h"

void UNanocodeSubsystem::Initialize(FSubsystemCollectionBase& Collection)
{
	Super::Initialize(Collection);
	const FString Directory = FPaths::ConvertRelativePathToFull(FPaths::Combine(FPaths::ProjectSavedDir(), TEXT("Nanocode")));
	IFileManager::Get().MakeDirectory(*Directory, true);
	const FString Config = FString::Printf(
		TEXT("{\"data_dir\":\"%s\",\"poll\":true,\"threads\":1,\"blocking_threads\":1,\"sqlite_readers\":0,\"sqlite_cache_bytes\":4194304,\"sqlite_mmap_bytes\":0}"),
		*Directory.ReplaceCharWithEscapedChar());
	const FTCHARToUTF8 Utf8(*Config);
	Handle = nanocode_start(reinterpret_cast<const uint8*>(Utf8.Get()), Utf8.Length(), &UNanocodeSubsystem::Receive, this);
}

void UNanocodeSubsystem::Deinitialize()
{
	nanocode_stop(Handle);
	Handle = nullptr;
	Super::Deinitialize();
}

void UNanocodeSubsystem::Tick(float DeltaTime)
{
	nanocode_poll(Handle, static_cast<size_t>(FMath::Max(MessagesPerTick, 0)));
}

TStatId UNanocodeSubsystem::GetStatId() const
{
	RETURN_QUICK_DECLARE_CYCLE_STAT(UNanocodeSubsystem, STATGROUP_Tickables);
}

void UNanocodeSubsystem::Send(const FString& Json)
{
	const FTCHARToUTF8 Utf8(*Json);
	nanocode_send(Handle, reinterpret_cast<const uint8*>(Utf8.Get()), Utf8.Length());
}

void UNanocodeSubsystem::Receive(void* Context, const uint8* Data, size_t Length)
{
	UNanocodeSubsystem* Self = static_cast<UNanocodeSubsystem*>(Context);
	const FUTF8ToTCHAR Text(reinterpret_cast<const ANSICHAR*>(Data), static_cast<int32>(Length));
	Self->OnMessage.Broadcast(FString(Text.Length(), Text.Get()));
}
