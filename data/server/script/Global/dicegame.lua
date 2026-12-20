Include("\\script\\dailogsys\\dailogsay.lua")
Include("\\script\\lib\\awardtemplet.lua")
Include("\\script\\activitysys\\npcdailog.lua")
Include("\\script\\update_feature\\songbac\\npc_choixeng.lua")
Include("\\script\\lib\\log.lua")
--------------------------------------------------------
tbSongBac = {}
tbSongBac.TienXu	 = 12								 --Task Xu
tbSongBac.TiLeWin	 = 30								 --Tỉ Lệ Win Cho Tài Xỉu - Chẵn Lẻ
tbSongBac.Member	 = 25								 --Tỉ Lệ Cho Member Win Oẳn Tù Tì
tbSongBac.Balane	 = 15								 --Tỉ Lệ 2 Bên Hòa Nhau Oẳn Tù Tì
tbSongBac.ChuSongBac	 = 60								 --Tỉ Lệ Cho Admin Win Oẳn Tù Tì
tbSongBac.MaxCount	 = 1000							 --Giới Hạn Xu Tham Gia Chơi
tbSongBac.StartTime	 = 1							 --Thời Gian Mở Cửa
tbSongBac.EndTime	 = 9999							 --Thơi Gian Kết Thúc
tbSongBac.TimeChat = "Thời Gian Mở Cửa Từ <color=red>08h:00<color> Đến <color=red>22h:00<color> Hàng Ngày"

tbSongBac.FormulaList = {
	[1]={szName="Ta Muốn Chơi Bầu Cua"},
	[2]={szName="Ta Muốn Chơi Tài Xỉu"},
	[3]={szName="Ta Muốn Chơi Chẵn Lẻ"},
	[4]={szName="Ta Muốn Chơi Oẳn Tù Tì"},
	[5]={szName="Ta Muốn Chơi Đánh Xèng"},
}

tbSongBac.SelecList = {
	[1]={szName="Xem Thông Tin Đặt Cửa"},
	[2]={szName="Ta Muốn Chơi 1 Ván"},
	[3]={szName="Tài"},
	[4]={szName="Xỉu"},
	[5]={szName="Chẵn"},
	[6]={szName="Lẻ"},
	[7]={szName="Kéo"},
	[8]={szName="Búa"},
	[9]={szName="Bao"},
	[10]={szName="Xem Kết Quả Đặt Cược"},
	[11]={szName="Ta Muốn Thử 1 Ván Xem Sao"},
	[12]={szName="Nạp Xèng"},
	[13]={szName="Ta Muốn Rút Xèng"},
	[14]={szName="Ta Muốn Bán Xèng"},
	[15]={szName="Ta Muốn Mua Xèng"},
}
-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
function tbSongBac:ThamGia()
local nTimes = tonumber(GetLocalDate("%H%M"))
local szTitle = "Xin Chào! Ta Mở Sòng Bạc Đã Nhiều Năm Rồi, Không Biết\nCó Bao Nhiều Anh Hùng Hiệp Sĩ Vào Đây Thách Đấu Vui\nChơi Giải Trí Có Thưởng, Ngươi Có Muốn Thử 1 Ván Không Biết Đâu Đổi Đời."
	if (ChuSongBac == 1) then
		if (nTimes >= self.StartTime and nTimes < self.EndTime) then
			local tbOpt = {
				{self.FormulaList[1].szName, tbSongBac.BauCua, {tbSongBac}},
				{self.FormulaList[2].szName, tbSongBac.TaiXiu, {tbSongBac}},
				{self.FormulaList[3].szName, tbSongBac.ChanLe, {tbSongBac}},
				{self.FormulaList[4].szName, tbSongBac.DatCuocXu, {tbSongBac}},
				{self.FormulaList[5].szName, tbSongBac.ChoiXeng, {tbSongBac}},
				{"Thôi Ta Không Chơi Nữa"},
			}
			CreateNewSayEx(szTitle, tbOpt)
		else
			Talk(1,"","<color=yellow>"..self.TimeChat.."<color>")
		end
	else
		Talk(1,"","<color=red>Tính Năng Này Đã Tạm Đóng<color>")
	end
end
--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
----------------------------------------------------------------------------------Chơi Bầu Cua----------------------------------------------------------------------------------------------------------
--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
function tbSongBac:BauCua()
	local szTitle = "Các Hạ Hãy Chọn Cửa Nào"
	local tbOpt = {
		{self.SelecList[1].szName, showFishGate},
		{self.SelecList[2].szName, OnChoseKind},
		{"Hủy Bỏ"},
	}
	CreateNewSayEx(szTitle, tbOpt)
end
--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
---------------------------------------------------------------------------------Chơi Tài Xỉu-----------------------------------------------------------------------------------------------------------
--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
function tbSongBac:TaiXiu()
	local szTitle = "Các Hạ Hãy Chọn Cửa Nào"
	local tbOpt = {
		{self.SelecList[3].szName, tbSongBac.DatCuocTai, {tbSongBac}},
		{self.SelecList[4].szName, tbSongBac.DatCuocXiu, {tbSongBac}},
		{"Hủy Bỏ"},
	}
	CreateNewSayEx(szTitle, tbOpt)
end
-------------------------------Tài----------------------------------------------------->>
function tbSongBac:DatCuocTai()
	AskClientForNumber("DatCuocTai",0,self.MaxCount,"Xu Đặt Cược")
end
	
function DatCuocTai(num)
local nTienXu = HN_GetTaskID(tbSongBac.TienXu)
local nXu = CalcEquiproomItemCount(4,417,1,1)
	if (nXu >= 1) then
		if (nXu >= num) then
			ConsumeEquiproomItem(num,4,417,1,-1) HN_SetTaskID(tbSongBac.TienXu,nTienXu+num)
			Talk(1,"KetQuaTai","<color=yellow>"..GetName().." <color=green>Đã Đặt Cược <color=red>"..num.."<color> Xu<color> Chọn [<color=fire>Tài<color>]")
		else
			Talk(1,"","Các Hạ Không Đủ Tiền Đặt Cược Định Lừa Ta Hả")
		end
	else
		Talk(1,"","Ngươi Không Có Tiền Mà Dám Chơi Sòng Bạc Hả")
	end	
end

function KetQuaTai()
	local tbAward = {
		{nRate = tbSongBac.TiLeWin,
			pFun = function (nItemCount, szLogTitle)
				Talk(1,"Win","<color=green>Kết Quả Lần Này: [<color=fire>Tài<color>]")
			end,
		},
		{nRate = 100-tbSongBac.TiLeWin,
			pFun = function (nItemCount, szLogTitle)
				Talk(1,"close","<color=green>Kết Quả Lần Này: [<color=fire>Xỉu<color>]")
			end,
		},
	}
	tbAwardTemplet:GiveAwardByList(tbAward,1)
end
------------------------------Xỉu-------------------------------------------------->>
function tbSongBac:DatCuocXiu()
	AskClientForNumber("DatCuocXiu",0,self.MaxCount,"Xu Đặt Cược")
end
	
function DatCuocXiu(num)
local nTienXu = HN_GetTaskID(tbSongBac.TienXu)
local nXu = CalcEquiproomItemCount(4,417,1,1)
	if (nXu >= 1) then
		if (nXu >= num) then
			ConsumeEquiproomItem(num,4,417,1,-1) HN_SetTaskID(tbSongBac.TienXu,nTienXu+num)
			Talk(1,"KetQuaXiu","<color=yellow>"..GetName().." <color=green>Đã Đặt Cược <color=red>"..num.."<color> Xu<color> Chọn [<color=fire>Xỉu<color>]")
		else
			Talk(1,"","Các Hạ Không Đủ Tiền Đặt Cược Định Lừa Ta Hả")
		end
	else
		Talk(1,"","Ngươi Không Có Tiền Mà Dám Chơi Sòng Bạc Hả")
	end	
end

function KetQuaXiu()
	local tbAward = {
		{nRate = tbSongBac.TiLeWin,
			pFun = function (nItemCount, szLogTitle)
				Talk(1,"Win","<color=green>Kết Quả Lần Này: [<color=fire>Xỉu<color>]")
			end,
		},
		{nRate = 100-tbSongBac.TiLeWin,
			pFun = function (nItemCount, szLogTitle)
				Talk(1,"close","<color=green>Kết Quả Lần Này: [<color=fire>Tài<color>]")
			end,
		},
	}
	tbAwardTemplet:GiveAwardByList(tbAward,1)
end
--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
---------------------------------------------------------------------------------Chơi Tài Xỉu-----------------------------------------------------------------------------------------------------------
--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
function tbSongBac:ChanLe()
	local szTitle = "Các Hạ Hãy Chọn Cửa Nào Chẵn Hãy Lẻ"
	local tbOpt = {
		{self.SelecList[5].szName, tbSongBac.DatCuocChan, {tbSongBac}},
		{self.SelecList[6].szName, tbSongBac.DatCuocLe, {tbSongBac}},
		{"Hủy Bỏ"},
	}
	CreateNewSayEx(szTitle, tbOpt)
end
-------------------------------Chẵn----------------------------------------------------->>
function tbSongBac:DatCuocChan()
	AskClientForNumber("DatCuocChan",0,self.MaxCount,"Xu Đặt Cược")
end
	
function DatCuocChan(num)
local nTienXu = HN_GetTaskID(tbSongBac.TienXu)
local nXu = CalcEquiproomItemCount(4,417,1,1)
	if (nXu >= 1) then
		if (nXu >= num) then
			ConsumeEquiproomItem(num,4,417,1,-1) HN_SetTaskID(tbSongBac.TienXu,nTienXu+num)
			Talk(1,"KetQuaChan","<color=yellow>"..GetName().." <color=green>Đã Đặt Cược <color=red>"..num.."<color> Xu<color> Chọn [<color=fire>Chẵn<color>]")
		else
			Talk(1,"","Các Hạ Không Đủ Tiền Đặt Cược Định Lừa Ta Hả")
		end
	else
		Talk(1,"","Ngươi Không Có Tiền Mà Dám Chơi Sòng Bạc Hả")
	end
end

function KetQuaChan()
	local tbAward = {
		{nRate = tbSongBac.TiLeWin,
			pFun = function (nItemCount, szLogTitle)
				Talk(1,"Win","<color=green>Kết Quả Lần Này: [<color=fire>Chẵn<color>]")
			end,
		},
		{nRate = 100-tbSongBac.TiLeWin,
			pFun = function (nItemCount, szLogTitle)
				Talk(1,"close","<color=green>Kết Quả Lần Này: [<color=fire>Lẻ<color>]")
			end,
		},
	}
	tbAwardTemplet:GiveAwardByList(tbAward,1)
end
------------------------------Lẻ-------------------------------------------------->>
function tbSongBac:DatCuocLe()
	AskClientForNumber("DatCuocLe",0,self.MaxCount,"Xu Đặt Cược")
end
	
function DatCuocLe(num)
local nTienXu = HN_GetTaskID(tbSongBac.TienXu)
local nXu = CalcEquiproomItemCount(4,417,1,1)
	if (nXu >= 1) then
		if (nXu >= num) then
			ConsumeEquiproomItem(num,4,417,1,-1) HN_SetTaskID(tbSongBac.TienXu,nTienXu+num)
			Talk(1,"KetQuaLe","<color=yellow>"..GetName().." <color=green>Đã Đặt Cược <color=red>"..num.."<color> Xu<color> Chọn [<color=fire>Lẻ<color>]")
		else
			Talk(1,"","Các Hạ Không Đủ Tiền Đặt Cược Định Lừa Ta Hả")
		end
	else
		Talk(1,"","Ngươi Không Có Tiền Mà Dám Chơi Sòng Bạc Hả")
	end
end

function KetQuaLe()
	local tbAward = {
		{nRate = tbSongBac.TiLeWin,
			pFun = function (nItemCount, szLogTitle)
				Talk(1,"Win","<color=green>Kết Quả Lần Này: [<color=fire>Lẻ<color>]")
			end,
		},
		{nRate = 100-tbSongBac.TiLeWin,
			pFun = function (nItemCount, szLogTitle)
				Talk(1,"close","<color=green>Kết Quả Lần Này: [<color=fire>Chẵn<color>]")
			end,
		},
	}
	tbAwardTemplet:GiveAwardByList(tbAward,1)
end
----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
---------------------------------------------------------------------------------Chơi Oẳn Tù Tì-----------------------------------------------------------------------------------------------------------
----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
function tbSongBac:DatCuocXu()
	AskClientForNumber("DatCuocXu",0,self.MaxCount,"Xu Đặt Cược")
end
	
function DatCuocXu(num)
local nTienXu = HN_GetTaskID(tbSongBac.TienXu)
local nXu = CalcEquiproomItemCount(4,417,1,1)
	if (nXu >= 1) then
		if (nXu >= num) then
			ConsumeEquiproomItem(num,4,417,1,-1) HN_SetTaskID(tbSongBac.TienXu,nTienXu+num)
			Talk(1,"OanTuTi","<color=yellow>"..GetName().." <color=green>Đã Đặt Cược <color=red>"..num.."<color> Xu<color> Tham Gia Chơi Oẳn Tù Tì")
		else
			Talk(1,"","Các Hạ Không Đủ Tiền Đặt Cược Định Lừa Ta Hả")
		end
	else
		Talk(1,"","Ngươi Không Có Tiền Mà Dám Chơi Sòng Bạc Hả")
	end
end

function OanTuTi()
	local szTitle = "Nào Bắt Đầu Chơi Nào 1,2,3 Ra Cái Gì Ra Cái Này"
	local tbOpt = {
		{tbSongBac.SelecList[7].szName, DatCuocKeo},
		{tbSongBac.SelecList[8].szName, DatCuocBua},
		{tbSongBac.SelecList[9].szName, DatCuocBao},
		{"Hủy Bỏ"},
	}
	CreateNewSayEx(szTitle, tbOpt)
end

function DatCuocKeo()
	local tbAward = {
		{nRate = tbSongBac.Member,
			pFun = function (nItemCount, szLogTitle)
				Talk(2,"Win","<color=green>"..GetName().." Chọn [<color=fire>Kéo<color>]\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tVS\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tChủ Sòng Bạc Chọn [<color=fire>Bao<color>]","<color=green>"..GetName().." Đã Dành Thắng Cuộc")
			end,
		},
		{nRate = tbSongBac.Balane,
			pFun = function (nItemCount, szLogTitle)
				Talk(2,"ChoiLai","<color=green>"..GetName().." Chọn [<color=fire>Kéo<color>]\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tVS\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tChủ Sòng Bạc Chọn [<color=fire>Kéo<color>]","<color=green>2 Bên Hòa Nhau Ta Chơi Lại Nhé")
			end,
		},
		{nRate = tbSongBac.ChuSongBac,
			pFun = function (nItemCount, szLogTitle)
				Talk(2,"close","<color=green>"..GetName().." Chọn [<color=fire>Kéo<color>]\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tVS\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tChủ Sòng Bạc Chọn [<color=fire>Búa<color>]","<color=green>Chủ Sòng Bài Đã Dành Thắng Cuộc")
			end,
		},
	}
	tbAwardTemplet:GiveAwardByList(tbAward,1)
end

function DatCuocBua()
	local tbAward = {
		{nRate = tbSongBac.Member,
			pFun = function (nItemCount, szLogTitle)
				Talk(2,"Win","<color=green>"..GetName().." Chọn [<color=fire>Búa<color>]\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tVS\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tChủ Sòng Bạc Chọn [<color=fire>Kéo<color>]","<color=green>"..GetName().." Đã Dành Thắng Cuộc")
			end,
		},
		{nRate = tbSongBac.Balane,
			pFun = function (nItemCount, szLogTitle)
				Talk(2,"ChoiLai","<color=green>"..GetName().." Chọn [<color=fire>Búa<color>]\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tVS\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tChủ Sòng Bạc Chọn [<color=fire>Búa<color>]","<color=green>2 Bên Hòa Nhau Ta Chơi Lại Nhé")
			end,
		},
		{nRate = tbSongBac.ChuSongBac,
			pFun = function (nItemCount, szLogTitle)
				Talk(2,"close","<color=green>"..GetName().." Chọn [<color=fire>Búa<color>]\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tVS\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tChủ Sòng Bạc Chọn [<color=fire>Bao<color>]","<color=green>Chủ Sòng Bài Đã Dành Thắng Cuộc")
			end,
		},
	}
	tbAwardTemplet:GiveAwardByList(tbAward,1)
end

function DatCuocBao()
	local tbAward = {
		{nRate = tbSongBac.Member,
			pFun = function (nItemCount, szLogTitle)
				Talk(2,"Win","<color=green>"..GetName().." Chọn [<color=fire>Bao<color>]\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tVS\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tChủ Sòng Bạc Chọn [<color=fire>Búa<color>]","<color=green>"..GetName().." Đã Dành Thắng Cuộc")
			end,
		},
		{nRate = tbSongBac.Balane,
			pFun = function (nItemCount, szLogTitle)
				Talk(2,"ChoiLai","<color=green>"..GetName().." Chọn [<color=fire>Bao<color>]\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tVS\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tChủ Sòng Bạc Chọn [<color=fire>Bao<color>]","<color=green>2 Bên Hòa Nhau Ta Chơi Lại Nhé")
			end,
		},
		{nRate = tbSongBac.ChuSongBac,
			pFun = function (nItemCount, szLogTitle)
				Talk(2,"close","<color=green>"..GetName().." Chọn [<color=fire>Bao<color>]\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tVS\n\n\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\tChủ Sòng Bạc Chọn [<color=fire>Kéo<color>]","<color=green>Chủ Sòng Bài Đã Dành Thắng Cuộc")
			end,
		},
	}
	tbAwardTemplet:GiveAwardByList(tbAward,1)
end
--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
------------------------------------------------------------------------------Chơi Xèng-----------------------------------------------------------------------------------------------------------------
--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
function tbSongBac:ChoiXeng()
	local tbOpt = {
		{self.SelecList[10].szName, XemKetQua},
		{self.SelecList[11].szName, ChoiNgay},
		{self.SelecList[12].szName, NapXeng},
		{self.SelecList[13].szName, RutXeng},
		{self.SelecList[14].szName, DoiXeng},
		{self.SelecList[15].szName, MuaXeng},
		{"Hủy Bỏ"},
	}
	CreateNewSayEx("<color=yellow>Các Hạ Hiện Đang Có: <color=red>"..HN_GetTaskID(nDiemTichLuy).."<color> Điểm Tích Lũy\nCó Muốn Thử Ván Vận May Không Biết Đâu Đổi Đời<color>", tbOpt)
end
--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
---------------------------------------------------------------------------Kết Quả Trao Thưởng-----------------------------------------------------------------------------------------------------------
--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
function Win()
local tbXu = HN_GetTaskID(tbSongBac.TienXu)*2
tbAwardTemplet:GiveAwardByList({tbProp={4,417,1,1,0,0},nCount=tbXu},1) HN_SetTaskID(tbSongBac.TienXu,0)
Msg2SubWorld("Chúc Mừng "..GetName().." Đã Thắng Chủ Sòng Bài Nhận Được "..tbXu.." Xu")
logplayer("dulieu/songbac.txt",""..GetAccount().."  "..GetName().."\t "..tonumber(GetLocalDate("%Y%m%d%H%M")).."   "..GetIP().."\t Đã Thắng Chủ Sòng Bài Nhận Được "..tbXu.." Tiền Xu")
end

function ChoiLai()
local tbXu = HN_GetTaskID(tbSongBac.TienXu)
tbAwardTemplet:GiveAwardByList({tbProp={4,417,1,1,0,0},nCount=tbXu},1) HN_SetTaskID(tbSongBac.TienXu,0) Msg2Player("2 Bên Hòa Nhau "..GetName().." Nhận Lại Tiền Xu")
end

function close()
Msg2SubWorld("Ha...Ha...! Ngươi Đã Thua Rồi.") HN_SetTaskID(tbSongBac.TienXu,0)
logplayer("dulieu/songbac.txt",""..GetAccount().."  "..GetName().."\t "..tonumber(GetLocalDate("%Y%m%d%H%M")).."   "..GetIP().."\t Đã Thua Chủ Sòng Bài")
end

function logplayer(zFile,szMsg)
	local handle = openfile(zFile,"a")
	write(handle,format("%s\n",szMsg));
	closefile(handle);
end

function main()
dofile("script/global/dicegame.lua")
tbSongBac:ThamGia()
end;
--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------