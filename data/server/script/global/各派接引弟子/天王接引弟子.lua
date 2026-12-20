-- 天王接引弟子 模板 天王将领
-- By: Dan_Deng(2003-10-28) 由人物对话修改而来
-- Update: Dan_Deng(2004-05-25) 体服技能全开修改（调用外部文件方式）
Include("\\script\\task\\newtask\\newtask_head.lua")
Include("\\script\\task\\newtask\\education\\knowmagic.lua")
Include("\\script\\global\\skills_table.lua")
Include("\\script\\global\\map_helper.lua")
Include( "\\script\\missions\\freshman_match\\head.lua" )

npc_name = "Thiên Vương Tướng Lĩnh"

function default_talk()
	player_Faction = GetFaction()
	Uworld1000 = nt_getTask(1000)
	if (( Uworld1000 == 240 ) or ( Uworld1000 == 250 )) and ( GetLastFactionNumber() == 1 ) then
			nt_setTask(1000,250)
			Talk(1,"Uworld1000_jiaoyutianwang","Ngươi đã là đệ tử của bổn giáo, không cần đi nữa, có thể trực tiếp gặp Long Ngũ nói chuyện.")
	elseif (player_Faction == "emei") then				
		Talk(1,"","Thanh Hiểu Sư Thái của quý phái tinh thông phật học, võ nghệ cao cường, bổn môn ngưỡng mộ đã lâu!")
	elseif (player_Faction == "cuiyan") then				
		Talk(1,"","Nữ nhân vốn đã phiền, nữ nhân biết võ công lại càng phiền hơn! Người của quý phái chúng ta không dám trêu vào!")
	elseif (player_Faction == "tangmen") then
		Talk(1,"","Người học võ cần phải quang minh lỗi lạc! Ta ghét nhất bọn người dùng ám khí hạ độc thủ người khác!")
	elseif (player_Faction == "wudu") then				
		Talk(1,"","Tuy bổn bang không mê muội tín nhiệm bất cứ danh môn chính phái nào nhưng cũng coi khinh bọn hạ độc đê hèn!")
	elseif (player_Faction == "shaolin") then				
		Talk(1,"","Công phu Thiếu Lâm thì có gì hay ho? Hòa thượng đọc kinh giỏi mới là đúng, học người ta đánh nhau để làm gi?")
	elseif (player_Faction == "wudang") then				
		Talk(1,"","Xin chuyển lời hỏi thăm của tại hạ đến Đạo Nhất Chân Nhân! Có dịp sẽ đến để thỉnh giáo người!")
	elseif (player_Faction == "kunlun") then				
		Talk(1,"","Quý phái gần đây phát triển thần tốc! Quả không phải hư danh! Nhưng cũng đừng quá xem thường võ lâm Trung nguyên!")
	elseif (player_Faction == "tianren") then				
		Talk(1,"","Chúng ta quyết không giao hảo với bọn người Kim!")
	elseif (player_Faction == "gaibang") then
		Talk(1,"","Quý bang và bổn bang hợp thành Thiên hạ lưỡng đại bang, có cơ hội chúng ta nên thân thiết hơn nữa")
	elseif (player_Faction == "tianwang") then
		Say("Huynh đệ! Có muốn ta đưa về đảo không?",4,"Được! Đa tạ huynh đài!/return_yes", "Tìm hiểu khu vực luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Không cần đâu! Đa tạ!  /no")
--		Say("天王将领：不好意思，因为有些人的任务状态不正确，我们正在重新为门下弟子进行检查。你要检查你的任务状态吗？如果你认为你的状态是正确的就不必检查了。",2,"检查/tw_check_yes","不用了/tw_check_no")
	elseif (nt_getTask(75) == 255) then		-- 学了野球拳的，不允许再入门派
		Talk(1,"","Tự học khổ luyện! Tại hạ vô cùng bội phục!")
	else						-- 只要不属于10个门派，不再单独检测“无门派”
		UTask_tw = nt_getTask(3)
--		if ((UTask_tw > 5*256) and (UTask_tw < 10*256)) then		-- 入门任务中
--			Talk(1,"","天王将领：你已经在天王岛孙道领处接了本帮的入门任务，但是尚未完成，你需要去巴陵县酒馆买到美酒“蓬莱春”")
		if (UTask_tw >= 70*256) then					--天王帮出师
			Say("Hảo huynh đệ! Chúng ta lại gặp nhau rồi! Có cơ hội ta sẽ uống rượu cùng nhau!",3,"Tìm hiểu sở trường luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Kết thúc đối thoại/no")
		elseif (UTask_tw == 5*256+80) and (GetByte(nt_getTask(38),1) == 127) then		-- 天王记名完成，但是有BUG的人的修补
			Talk(1,"","Thật xin lỗi! Lúc ngươi tiến hành nhiệm vụ Ký danh đệ tử, chúng ta ghi ghép có sai sót! Nhưng bây giờ đã sửa lại rồi")
			if (HaveMagic(29) >= 0) then		-- 学会了斩龙诀的（本门弟子），设置为已出师
				nt_setTask(3,70*256)
			else										-- 否则就清零，包括以前叛到少林的。
				nt_setTask(3,0)
			end
		else
			Talk(3, "select", "Bang chủ Dương Anh võ nghệ cao cường, gan dạ hơn người, không kém gì tu mi nam tử!", "Bổn môn quy luật uy nghiêm, người đông thế mạnh! Không ai trong thiên hạ dám coi khinh!", "Bổn bang vừa chống Kim vừa kháng Tống! Huynh đệ đều xuất thân là dân nghèo, phiêu bạt giang hồ là vì kế sinh nhai! Ai làm vua bọn ta chả cần quan tâm")
		end
	end
end;

function select()
	UTask_tw = nt_getTask(3)
	UTask_sl = nt_getTask(7)			-- 暂时不允许重返少林再重返天王。
	if ((UTask_sl > 5*256) and (UTask_sl < 10*256)) then		-- 已接了少林入门任务
		Talk(1,"","Tuy huynh đệ gia nhập phái Thiếu lâm nhưng rảnh rỗi vẫn có thể đến Thiên vương bang làm khách!")
	elseif (GetCamp() == 0) and (GetSeries() == 0) and (UTask_sl < 5*256) and (UTask_tw < 5*256) then		--金系、未入少林天王
		if (GetLevel() >= 10) then					--等级达到十级
			Say("Gia nhập bổn bang, chúng ta sẽ là huynh đệ một nhà, họa phúc cùng hưởng!", 3, "Gia nhập Thiên Vương Bang/go", "Để ta suy nghĩ kỹ lại xem/no","Tìm hiểu tinh hoa võ nghệ các môn phái/Uworld1000_knowmagic")
		else
			Talk(1,"","Căn bản của ngươi còn kém lắm! Hãy đi luyện tập thêm, bao giờ đến <color=Red>cấp 10<color> lại đến tìm ta!")
		end
	end
end;

function go()
	Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 240 ) or ( Uworld1000 == 250 ) then
		nt_setTask(1000,260)
	end
	SetRevPos(59,21)	  				--设置重生点
	nt_setTask(3, 10*256)
	SetFaction("tianwang")       			--玩家加入天王帮
	SetCamp(3)
	SetCurCamp(3)
	SetRank(43)
	nt_setTask(137,63)
	SetLastFactionNumber(1)
-- 直接处理流程
--	nt_setTask(3,80*256)
--	SetRank(69)
--	Msg2Player("欢迎你加入天王帮，测试中直接学会本门所有技能。")
	add_tw(GetLevel())			-- 调用skills_table.lua中的函数，参数为学到多少级技能。
-- 结束
	Msg2Player("Hoan nghênh bạn gia nhập Thiên Vương bang! Hãy khởi đầu từ một người Thị vệ!")
	Msg2Player("Học được võ công Kinh Lôi Trảm, Hồi Phong Lạc Nhạn, Trảm Long Quyết")
	AddNote("Gia nhập Thiên Vương Bang, trở thành Thị Vệ.")
	Msg2Faction("tianwang",GetName().." từ hôm nay gia nhập Thiên Vương bang, xin bái kiến các vị huynh đệ! Mong các vị quan tâm chỉ giáo!",GetName())
---off--	NewWorld(59,1552,3188)			--把玩家传送到门派入口
end;

function return_yes()
	NewWorld(59, 1425, 3472)			--把玩家传送到门派入口
end;

function tw_check_yes()
	if (GetSeries() ~= 0) then
		Talk(1,"","Ngũ hành của ngươi khác hệ Kim với bọn ta! Đến đây làm gì? Hãy lên diễn đàn học hỏi đi!")
	elseif (HaveMagic(41) >= 0) then		-- 做完了50级任务,血战八方
		nt_setTask(3,60*256)
		Talk(1,"","Ta đã phục hồi lại trạng thái nhiệm vụ của ngươi! Bây giờ ngươi có thể đi nhận nhiệm vụ xuất sư ")
	elseif (HaveMagic(37) >= 0) then		-- 做完了40级任务,泼风斩
		nt_setTask(3,50*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 40.")
	elseif (HaveMagic(36) >= 0) then		-- 做完了30级任务,天王战意
		nt_setTask(3,40*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 30.")
	elseif (HaveMagic(33) >= 0) then		-- 做完了20级任务,静心诀
		nt_setTask(3,30*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 20.")
	elseif (HaveMagic(23) >= 0) then		-- 做完了10级任务,天王枪法
		nt_setTask(3,20*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 10.")
	else
		nt_setTask(3,10*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã có thể nhận nhiệm vụ cấp 10.")
	end
end

function tw_check_no()
	Say("Huynh đệ! Có muốn ta đưa về đảo không?",2,"Được! Đa tạ huynh đài!/return_yes","Không cần đâu! Đa tạ!  /return_no")
end


function Uworld1000_jiaoyutianwang()
	nt_setTask(1000,260)
	Msg2Player("Đệ tử tiếp dẫn Thiên Vương bảo bạn đã là đệ tử của bang phái, có thể trực tiếp đi gặp Long Ngũ nói chuyện.")
end


function no()
end;


