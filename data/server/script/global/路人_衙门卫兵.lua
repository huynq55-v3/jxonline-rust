if (not __GOVERM_SOLDIER_H__) then
    __GOVERM_SOLDIER_H__ = 1;
Include("\\script\\missions\\springfestival\\dialog.lua");

function gsoldier_entance()
	local aryszContent = {	"Tìm hiểu thông tin khác/main_former",
							"Dạo này ta bận quá, tìm người khác đi!/OnCancel"};
							
	if (sf06_isactive() == 1) then
		tinsert(aryszContent, 1, "Hoạt động ngày Xuân/sf06_mainentrance");
	end;
	
	if (getn(aryszContent) > 2) then
		Say("<color=yellow>Vệ binh nha môn<color>: Quốc gia đang chiêu mộ người tài, xem ra ngươi cũng là một người học võ, có muốn giúp đỡ hay không?", getn(aryszContent), aryszContent);
	else
		main_former();
	end;
	
end;

function OnCancel()
	
end;
end; --// end of __GOVERM_SOLDIER_H__