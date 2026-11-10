#pragma once

#include "CoreMinimal.h"
#include "Subsystems/GameInstanceSubsystem.h"
#include "Tickable.h"
#include "NanocodeSubsystem.generated.h"

struct NanocodeHandle;

DECLARE_DYNAMIC_MULTICAST_DELEGATE_OneParam(FNanocodeMessage, const FString&, Json);

UCLASS()
class NANOCODE_API UNanocodeSubsystem : public UGameInstanceSubsystem, public FTickableGameObject
{
	GENERATED_BODY()

public:
	virtual void Initialize(FSubsystemCollectionBase& Collection) override;
	virtual void Deinitialize() override;

	virtual void Tick(float DeltaTime) override;
	virtual TStatId GetStatId() const override;
	virtual bool IsTickable() const override { return Handle != nullptr; }
	virtual bool IsTickableWhenPaused() const override { return true; }

	UFUNCTION(BlueprintCallable, Category = "Nanocode")
	void Send(const FString& Json);

	UPROPERTY(BlueprintAssignable, Category = "Nanocode")
	FNanocodeMessage OnMessage;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Nanocode")
	int32 MessagesPerTick = 16;

private:
	static void Receive(void* Context, const uint8* Data, size_t Length);

	NanocodeHandle* Handle = nullptr;
};
