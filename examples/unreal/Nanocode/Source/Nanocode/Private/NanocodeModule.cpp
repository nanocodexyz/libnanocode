#include "HAL/UnrealMemory.h"
#include "Modules/ModuleManager.h"
#include "nanocode.h"

static void* Allocate(void* Context, size_t Size, size_t Alignment)
{
	return FMemory::Malloc(Size, static_cast<uint32>(Alignment));
}

static void* Reallocate(void* Context, void* Pointer, size_t OldSize, size_t NewSize, size_t Alignment)
{
	return FMemory::Realloc(Pointer, NewSize, static_cast<uint32>(Alignment));
}

static void Release(void* Context, void* Pointer, size_t Size, size_t Alignment)
{
	FMemory::Free(Pointer);
}

class FNanocodeModule : public IModuleInterface
{
public:
	virtual void StartupModule() override
	{
		const NanocodeAllocator Allocator{nullptr, Allocate, Reallocate, Release};
		nanocode_set_allocator(&Allocator);
	}
};

IMPLEMENT_MODULE(FNanocodeModule, Nanocode)
