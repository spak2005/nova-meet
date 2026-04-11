import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { RecordingSettings } from "./RecordingSettings"

interface SettingTabsProps {
    setSaveSuccess: (success: boolean | null) => void;
    defaultTab?: string;
}

export function SettingTabs({ 
    setSaveSuccess,
    defaultTab = "recordingSettings",
}: SettingTabsProps) {

    const handleTabChange = () => {
        setSaveSuccess(null);
    };

    return (
        <Tabs defaultValue={defaultTab} className="w-full max-h-[calc(100vh-10rem)] overflow-y-auto" onValueChange={handleTabChange}>
  <TabsList>
    <TabsTrigger value="recordingSettings">Preferences</TabsTrigger>
  </TabsList>
  <TabsContent value="recordingSettings">
    <RecordingSettings />
  </TabsContent>
</Tabs>
    )
}
