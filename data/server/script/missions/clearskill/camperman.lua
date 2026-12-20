function main()
	Say("Bạn muốn tạm thời theo phe nào?", 4, "Phe chính nghĩa /ChangeCamp", "Phe tà ác /ChangeCamp", "Phe sát thủ /ChangeCamp", "Tạm thời không đổi /OnCancel");
end;

function ChangeCamp(nSel)
	SetFightState(1)
	if (nSel == 0) then 
		SetCurCamp(1)
	elseif (nSel == 1) then 
		SetCurCamp(2)
	else
		SetCurCamp(4)
	end;
end;

function OnCancel()
end;