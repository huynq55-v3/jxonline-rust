-- 各门派接引弟子脚本　翠烟门
-- By: Dan_Deng(2003-10-27)
-- Update: Dan_Deng(2004-05-25) 体服技能全开修改（调用外部文件方式）
Include("\\script\\task\\newtask\\newtask_head.lua")
Include("\\script\\task\\newtask\\education\\knowmagic.lua")
Include("\\script\\global\\skills_table.lua")
Include("\\script\\global\\map_helper.lua")
Include( "\\script\\missions\\freshman_match\\head.lua" )
npc_name = "Thúy Yên Hoa Sứ "

function default_talk()
	player_Faction = GetFaction()
	Uworld1000 = nt_getTask(1000)
	if (( Uworld1000 == 240 ) or ( Uworld1000 == 250 )) and ( GetLastFactionNumber() == 5 ) then
			nt_setTask(1000,250)
			Talk(1,"Uworld1000_jiaoyucuiyan","Ngươi đã là đệ tử của bổn phái, không cần phải đi, có thể gặp trực tiếp Long Ngũ nói chuyện.")
	elseif (player_Faction == "cuiyan") then		-- 本门
		Say("Muội lại lén đi chơi nữa ư?",4,"Uhm! Phiền tỷ tỷ đưa muội về!/return_yes","Tìm hiểu khu vực luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Tỷ cứ giả vờ như không thấy muội là được rồi!/no")
	elseif (player_Faction == "emei") then				
		Talk(1,"","Xinh đẹp như hoa tươi mà hằng ngày cứ đối diện với Thanh Đăng Cổ Phật!  Ta không thích các ngươi ở điểm này! ")
	elseif (player_Faction == "tangmen") then
		Talk(1,"","Hai phái chúng ta liên minh lại, không cần phải phân tranh nữa! Chẳng phải là hỷ sự ư?")
	elseif (player_Faction == "wudu") then
		Talk(1,"","Ta ghét nhất là cái bọn len lén hạ độc hại người!  ấy!  Không phải ta nói ngươi! ")
	elseif (player_Faction == "tianwang") then
		Talk(1,"","Dương Hồ của Thiên Vương bang các ngươi còn kém xa tỷ tỷ của ta, thiên hạ nam nhân quả nhiên chẳng ra gì hết! ")
	elseif (player_Faction == "shaolin") then
		Talk(1,"","Hòa thượng đầu trọc sao lại đến nơi của các nữ nhi thế này?! ")
	elseif (player_Faction == "wudang") then
		Talk(1,"","Quý môn lấy hiệp nghĩa làm trọng, nhưng không biết Đơn Tư Nam có biết hổ thẹn hay không mà cứ bám theo các sư tỷ xinh đẹp của chúng ta")
	elseif (player_Faction == "kunlun") then
		Talk(1,"","Côn Lôn phái phát triển thần tốc! Tiểu nữ rất ngưỡng mộ! ")
	elseif (player_Faction == "tianren") then
		Talk(1,"","Ai làm hoàng đế thì cũng mặc!  Nhưng các ngươi tàn sát sinh linh thì bổn cô nương không bỏ qua! ")
	elseif (player_Faction == "gaibang") then
		Talk(2,"","Đại hiệp!  Đừng qua đây! ","á! Bọ chét!!! ")
	elseif (nt_getTask(75) == 255) then		-- 学了野球拳的，不允许再入门派
		Talk(1,"","Tự học khổ luyện!  Tại hạ vô cùng bội phục! ")
	else						-- 只要不属于10个门派，不再单独检测“无门派”
		UTask_cy = nt_getTask(6)
--		if (GetSeries() == 2) and (GetCamp() == 4) and (GetLevel() >= 50) and (UTask_cy < 5*256) and (nt_getTask(1) == 70*256) then		-- 转门派任务启动
--			Say("翠烟花使：如花般的女子，偏要日日面对青灯古佛，何必呢。哪象我们翠烟门下，天天欢声笑语，那才是我们真正应该拥有的日子呀。",2,"有道理，那么我想改投翠烟该怎么办呢？/defection_get","青灯古佛本我所愿，姐姐不必多言/no")
		if ((UTask_cy > 5*256) and (UTask_cy < 10*256)) then		-- 入门任务中
			Talk(1,"","Muội tiếp nhận nhiệm vụ nhập môn đã lâu vẫn chưa hoàn thành! Chỉ cần thông qua khảo nghiệm Hoa Khôi trận thì chúng ta sẽ là tỷ muội tốt")
		elseif (UTask_cy >= 70*256) and (player_Faction ~= "cuiyan") then					--已经出师
			Say("Tỷ tỷ tại sao xuất sư vậy!  Cứ ở đây tự tại chẳng phải vui vẻ lắm sao!?",3,"Tìm hiểu sở trường luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Kết thúc đối thoại/no")
		else
			Talk(1,"enroll_select","Thúy Yên môn chúng ta tuy toàn là nữ, nhưng võ nghệ lấy 'Khinh, Khoái, Kỳ, Mỹ' mà nổi tiếng giang hồ. Tỷ muội tề tâm!  Trong giang hồ không ai dám coi khinh")
		end
	end
end;

function defection_get()
	Talk(1,"","Chỉ cần muội đến thỉnh cầu Thanh Hiểu Sư Thái xin chuyển qua Thúy Yên môn, sau đó đến trình kiến với Doãn Hàm Yên chưởng môn của ta thì có thể được!  Yên tâm!  Thanh Hiểu Sư Thái thông tình đạt lý, sẽ không làm khó muội đâu! ")
	nt_setTask(6,5*256+10)
	Msg2Player("Muốn gia nhập Thúy Yên môn, chỉ cần đến xin phép Thanh Hiểu Sư Thái sau đó đến trình kiến với Doãn Hàm Yên là được!")
	AddNote("Muốn gia nhập Thúy Yên môn, chỉ cần đến xin phép Thanh Hiểu Sư Thái sau đó đến trình kiến với Doãn Hàm Yên là được!")
end

function enroll_select()
	UTask_em = nt_getTask(1)
	UTask_cy = nt_getTask(6)
	if ((UTask_em > 5*256) and (UTask_em < 10*256)) then		-- 已接了翠烟入门任务
		Talk(1,"","Lại có thêm 1 người muốn đến cầu kinh niệm phật! Thật là đáng tiếc! ")
	elseif (GetSeries() == 2) and (GetCamp() == 0) and (UTask_em < 5*256) and (UTask_cy < 5*256) then		--水系、未入峨嵋翠烟
		if (GetLevel() >= 10) then						--等级达到十级
			Say("Muội có muốn gia nhập Thúy Yên môn của chúng ta không?", 3, "Gia nhập Thúy Yên Môn/go", "Để ta suy nghĩ kỹ lại xem/no","Tìm hiểu tinh hoa võ nghệ các môn phái/Uworld1000_knowmagic")
		else
			Talk(1,"","Trước tiên muội hãy luyện tập lại căn bản, đạt đến <color=Red>cấp 10<color> chúng ta sẽ là tỷ muội 1 nhà! ")
		end
	end		-- 不是水系的就不再多说话了。
end;

function go()
	Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 240 ) or ( Uworld1000 == 250 ) then
		nt_setTask(1000,260)
	end
	SetRevPos(154,61)		  				-- 重生点
	nt_setTask(6,10*256)						-- 直接入门
	SetFaction("cuiyan")      			--玩家加入峨嵋派
	SetCamp(3)
	SetCurCamp(3)
	SetRank(31)
	nt_setTask(137,66)
	SetLastFactionNumber(5)
-- 直接处理流程
--	nt_setTask(6,80*256)
--	SetRank(67)
--	Msg2Player("欢迎你加入翠烟门，测试中直接学会本门所有技能。")
	add_cy(GetLevel())			-- 调用skills_table.lua中的函数，参数为学到多少级技能。
-- 结束
	Msg2Player("Hoan nghênh bạn gia nhập Thúy Yên môn! Trở thành Hoa Tỳ. Họcđược Phong Hoa Tuyết Nguyệt, Phong Quyển Tàn Tuyết")
	AddNote("gia nhập Thúy Yên môn, trở thành Hoa Tỳ ")
	Msg2Faction("cuiyan",GetName().."từ hôm nay gia nhập Thúy Yên môn. Xin bái kiến các vị sư tỷ. Mong các vị quan tâm chỉ giáo!",GetName())
---off--	NewWorld(154, 403, 1361)			-- 传到门派中

end;

function return_yes()
	NewWorld(154, 403, 1361)			-- 传到门派中
end;

function cy_check_yes()					-- 由峨嵋改来。。。尚未相应更新
	if (GetSeries() ~= 2) then
		Talk(1,"","Ngũ hành của ngươi khác với bọn ta!  Đến đây làm gì? Hãy lên diễn đàn học hỏi thêm!")
	elseif (HaveMagic(91) >= 0) then		-- 做完了50级任务,佛光普照
		nt_setTask(1,60*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã có thể đi nhận nhiệm vụ xuất sư.")
	elseif (HaveMagic(88) >= 0) then		-- 做完了40级任务,不灭不绝
		nt_setTask(1,50*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 40.")
	elseif (HaveMagic(85) >= 0) then		-- 做完了30级任务,一叶知秋
		nt_setTask(1,40*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 30.")
	elseif (HaveMagic(82) >= 0) then		-- 做完了20级任务,四象同归
		nt_setTask(1,30*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 20.")
	elseif (HaveMagic(77) >= 0) then		-- 做完了10级任务,峨眉剑法
		nt_setTask(1,20*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 10.")
	else
		nt_setTask(1,10*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã có thể nhận nhiệm vụ cấp 10.")
	end
end;

function cy_check_no()
	Say("Muội lại lén đi chơi nữa ư?",2,"Uhm! Phiền tỷ tỷ đưa muội về!/return_yes","Tỷ cứ giả vờ như không thấy muội là được rồi!/no")
end

function Uworld1000_jiaoyucuiyan()
	nt_setTask(1000,260)
	Msg2Player("Đệ tử tiếp dẫn Thúy Yên môn bảo bạn có thể trực tiếp đi gặp Long Ngũ nói chuyện.")
end

function no()
end;
